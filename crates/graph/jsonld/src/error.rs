use std::fmt;

macro_rules! error_codes {
    ($($name:ident => $text:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum ErrorCode {
            $($name),+
        }

        impl ErrorCode {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$name => $text),+
                }
            }
        }
    };
}

error_codes! {
    CollidingKeywords => "colliding keywords",
    ConflictingIndexes => "conflicting indexes",
    ContextOverflow => "context overflow",
    CyclicIriMapping => "cyclic IRI mapping",
    InvalidIdValue => "invalid @id value",
    InvalidImportValue => "invalid @import value",
    InvalidIncludedValue => "invalid @included value",
    InvalidIndexValue => "invalid @index value",
    InvalidNestValue => "invalid @nest value",
    InvalidPrefixValue => "invalid @prefix value",
    InvalidPropagateValue => "invalid @propagate value",
    InvalidProtectedValue => "invalid @protected value",
    InvalidReverseValue => "invalid @reverse value",
    InvalidVersionValue => "invalid @version value",
    InvalidBaseDirection => "invalid base direction",
    InvalidBaseIri => "invalid base IRI",
    InvalidContainerMapping => "invalid container mapping",
    InvalidContextEntry => "invalid context entry",
    InvalidContextNullification => "invalid context nullification",
    InvalidDefaultLanguage => "invalid default language",
    InvalidIriMapping => "invalid IRI mapping",
    InvalidJsonLiteral => "invalid JSON literal",
    InvalidKeywordAlias => "invalid keyword alias",
    InvalidLanguageMapValue => "invalid language map value",
    InvalidLanguageMapping => "invalid language mapping",
    InvalidLanguageTaggedString => "invalid language-tagged string",
    InvalidLanguageTaggedValue => "invalid language-tagged value",
    InvalidLocalContext => "invalid local context",
    InvalidRemoteContext => "invalid remote context",
    InvalidReversePropertyMap => "invalid reverse property map",
    InvalidReversePropertyValue => "invalid reverse property value",
    InvalidReverseProperty => "invalid reverse property",
    InvalidScopedContext => "invalid scoped context",
    InvalidScriptElement => "invalid script element",
    InvalidSetOrListObject => "invalid set or list object",
    InvalidTermDefinition => "invalid term definition",
    InvalidTypeMapping => "invalid type mapping",
    InvalidTypeValue => "invalid type value",
    InvalidTypedValue => "invalid typed value",
    InvalidValueObjectValue => "invalid value object value",
    InvalidValueObject => "invalid value object",
    InvalidVocabMapping => "invalid vocab mapping",
    IriConfusedWithPrefix => "IRI confused with prefix",
    KeywordRedefinition => "keyword redefinition",
    LoadingDocumentFailed => "loading document failed",
    LoadingRemoteContextFailed => "loading remote context failed",
    MultipleContextLinkHeaders => "multiple context link headers",
    ProcessingModeConflict => "processing mode conflict",
    ProtectedTermRedefinition => "protected term redefinition",
    InvalidFrame => "invalid frame",
    InvalidEmbedValue => "invalid @embed value",
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid { code: ErrorCode, detail: String },
    ContextNeeded(String),
    TripleTerm,
    TooDeep(usize),
    TooLarge(usize),
    Cancelled,
}

impl Error {
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            Self::Invalid { code, .. } => Some(*code),
            Self::ContextNeeded(_) => Some(ErrorCode::LoadingRemoteContextFailed),
            Self::TripleTerm | Self::TooDeep(_) | Self::TooLarge(_) | Self::Cancelled => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { code, detail } => write!(f, "{code}: {detail}"),
            Self::ContextNeeded(iri) => write!(f, "the context {iri} was not supplied"),
            Self::TripleTerm => f.write_str("JSON-LD has no form for an RDF 1.2 triple term"),
            Self::TooDeep(limit) => write!(f, "the document nests more than {limit} levels"),
            Self::TooLarge(limit) => {
                write!(
                    f,
                    "the framed document has more than {limit} nodes and values"
                )
            },
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn invalid(code: ErrorCode, detail: impl Into<String>) -> Error {
    Error::Invalid {
        code,
        detail: detail.into(),
    }
}
