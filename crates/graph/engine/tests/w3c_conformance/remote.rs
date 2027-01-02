//! W3C's tests of the protocols. They are written for servers: the stand-in is one, and shows with them that it
//! follows the rules. Then our requests for the same operations go to it.

use mere::acquire::remote::{Grant, Response};
use oxrdf::{NamedNode, Term};
use url::Url;

use crate::manifest::{Index, MF};
use crate::stand_in::Wire;

mod federated;
mod graph_store;
mod protocol;
mod store;

const HT: &str = "http://www.w3.org/2011/http#";
const CNT: &str = "http://www.w3.org/2011/content#";
const HOST: &str = "http://www.example";

/// A request, and what has to come back.
struct Exchange {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    expected: Expected,
}

struct Expected {
    /// A status is right if it is one of these, or in the class of one that ends in `xx`.
    statuses: Vec<String>,
    boolean: Option<bool>,
    /// `boolean`, `tabular` or `RDF`
    format: Option<String>,
    /// The next requests write the address of the new graph with this name.
    location: Option<String>,
    body: Option<String>,
}

fn exchanges(index: &Index, test: &str) -> Vec<Exchange> {
    let one = |subject: &str, name: String| index.objects(subject, &name).into_iter().next();
    let node = |subject: &str, name: String| one(subject, name).map(|node| node.to_string());
    let text = |subject: &str, name: String| match one(subject, name)? {
        Term::Literal(text) => Some(text.value().to_owned()),
        other => panic!("{other} is no text"),
    };
    let body = |subject: &str| {
        let body = node(subject, format!("{HT}body"))?;
        let encoding = text(&body, format!("{CNT}characterEncoding")).unwrap();
        Some((text(&body, format!("{CNT}chars")).unwrap(), encoding))
    };
    let action = node(test, format!("{MF}action")).unwrap();
    let requests = index.list(&one(&action, format!("{HT}requests")).unwrap());
    assert!(!requests.is_empty(), "{test}");
    let exchange = |request: Term| {
        let request = request.to_string();
        let back = node(&request, format!("{HT}resp")).unwrap();
        let expected = |name: &str| text(&back, format!("{MF}expected{name}"));
        let statuses = ["Status", "StatusClass"].map(|name| {
            let names = index.objects(&back, &format!("{MF}expected{name}"));
            names.iter().map(status).collect::<Vec<_>>()
        });
        let headers = one(&request, format!("{HT}headers"));
        let headers = headers.iter().flat_map(|head| index.list(head));
        let headers = headers.map(|header| {
            let part = |name: &str| text(&header.to_string(), format!("{HT}field{name}"));
            (part("Name").unwrap(), part("Value").unwrap())
        });
        Exchange {
            method: text(&request, format!("{HT}methodName")).unwrap(),
            path: text(&request, format!("{HT}absolutePath")).unwrap(),
            headers: headers.collect(),
            body: match body(&request) {
                None => Vec::new(),
                Some((text, encoding)) if encoding == "UTF-16" => {
                    text.encode_utf16().flat_map(u16::to_be_bytes).collect()
                },
                Some((text, _)) => text.into_bytes(),
            },
            expected: Expected {
                statuses: statuses.concat(),
                boolean: expected("Boolean").map(|value| value == "true"),
                format: expected("Format"),
                location: expected("Location"),
                body: body(&back).map(|(text, _)| text),
            },
        }
    };
    requests.into_iter().map(exchange).collect()
}

fn status(name: &Term) -> String {
    let name = name.to_string();
    let name = name.rsplit(['#', '>']).nth(1).unwrap();
    let code = match name {
        "OK" => "200",
        "Created" => "201",
        "Accepted" => "202",
        "NoContent" => "204",
        "NotFound" => "404",
        class => class.strip_prefix("StatusCode").unwrap(),
    };
    code.to_owned()
}

impl Exchange {
    fn wire(&self) -> Wire {
        Wire {
            method: self.method.clone(),
            url: Url::parse(&format!("{HOST}{}", self.path)).unwrap(),
            headers: self.headers.clone(),
            body: self.body.clone(),
        }
    }
}

impl Expected {
    fn check_status(&self, response: &Response) -> Result<(), String> {
        let got = response.status.to_string();
        let right = |status: &String| match status.strip_suffix("xx") {
            Some(class) => got.starts_with(class),
            None => got == *status,
        };
        if self.statuses.iter().any(right) {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&response.body);
        Err(format!("status {got}, not {:?}: {text}", self.statuses))
    }
}

/// The permission to do everything there.
fn grant(address: &str) -> Grant {
    let grant = Grant::new(NamedNode::new(address.to_owned()).unwrap());
    grant.unwrap().with_writing()
}
