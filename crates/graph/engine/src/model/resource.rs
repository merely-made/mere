use super::{FrozenLink, FrozenSelection};
use periplus::{Address, Addressed, Identified};
use uuid::Uuid;

pub const TAGGED_WITH_IRI: &str = "https://mere.computer/ns/rel#taggedWith";

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceNode {
    container: periplus::Container<Uuid>,
    nested_selection: Option<FrozenSelection>,
    nested_link: Option<FrozenLink>,
}

impl ResourceNode {
    pub fn new(iri: &str) -> Self {
        let canonical = periplus::canonical_url(iri);
        Self::from_canonical_iri(&canonical)
    }

    pub fn for_term(iri: &str) -> Self {
        Self::from_canonical_iri(iri)
    }

    pub fn from_canonical_iri(canonical: &str) -> Self {
        Self {
            nested_selection: None,
            nested_link: None,
            container: periplus::Container::with_identity(
                periplus::resource_id_from_canonical_iri(canonical),
            )
            .with_address_record(Address::new(canonical)),
        }
    }

    pub fn with_frozen(
        mut self,
        selection: Option<FrozenSelection>,
        link: Option<FrozenLink>,
    ) -> Self {
        self.nested_selection = selection;
        self.nested_link = link;
        self
    }

    pub fn nested_selection(&self) -> Option<&FrozenSelection> {
        self.nested_selection.as_ref()
    }

    pub fn nested_link(&self) -> Option<&FrozenLink> {
        self.nested_link.as_ref()
    }

    pub fn id(&self) -> Uuid {
        self.container.id
    }

    pub fn canonical_iri(&self) -> &str {
        self.container.addresses[0].as_str()
    }
}

impl Identified for ResourceNode {
    type Id = Uuid;

    fn id(&self) -> &Uuid {
        &self.container.id
    }
}

impl Addressed for ResourceNode {
    fn addresses(&self) -> Vec<Address> {
        self.container.addresses.clone()
    }
}
