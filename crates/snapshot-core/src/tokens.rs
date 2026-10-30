//! Token counts: exact offline BPE where available, a labelled estimate otherwise.
//! The model table is data (`models.toml`); config can add or override entries.

use std::collections::BTreeMap;

use tiktoken_rs::CoreBPE;

pub const DEFAULT_MODEL: &str = "gpt-4o";

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSpec {
    pub context_window: u64,
    /// "o200k_base", "cl100k_base" or "estimate".
    pub tokenizer: String,
    /// Required when `tokenizer = "estimate"`.
    #[serde(default)]
    pub chars_per_token: Option<f64>,
}

#[derive(Clone)]
pub struct Model {
    pub name: String,
    pub context_window: u64,
    pub exact: bool,
    counter: Counter,
}

#[derive(Clone, Copy)]
enum Counter {
    Bpe(&'static CoreBPE),
    Estimate(f64),
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Model({}, {} tokens, exact: {})", self.name, self.context_window, self.exact)
    }
}

impl Model {
    pub fn count(&self, text: &str) -> usize {
        match self.counter {
            Counter::Bpe(bpe) => bpe.count_ordinary(text),
            Counter::Estimate(ratio) => (text.chars().count() as f64 / ratio).ceil() as usize,
        }
    }

    /// May exceed 100.
    pub fn percent(&self, tokens: usize) -> f64 {
        tokens as f64 * 100.0 / self.context_window as f64
    }
}

/// Built-in table plus `extra` (from config); `extra` wins on a name clash.
pub fn model(name: &str, extra: &BTreeMap<String, ModelSpec>) -> Result<Model, String> {
    let table = table(extra);
    let spec = table
        .get(name)
        .ok_or_else(|| format!("unknown model `{name}`; known models: {}", model_names(extra).join(", ")))?;
    let counter = match spec.tokenizer.as_str() {
        "o200k_base" => Counter::Bpe(tiktoken_rs::o200k_base_singleton()),
        "cl100k_base" => Counter::Bpe(tiktoken_rs::cl100k_base_singleton()),
        "estimate" => match spec.chars_per_token {
            Some(r) if r > 0.0 => Counter::Estimate(r),
            _ => return Err(format!("model `{name}`: tokenizer \"estimate\" needs chars_per_token > 0")),
        },
        other => return Err(format!("model `{name}`: unknown tokenizer `{other}`")),
    };
    Ok(Model {
        name: name.to_string(),
        context_window: spec.context_window,
        exact: matches!(counter, Counter::Bpe(_)),
        counter,
    })
}

pub fn model_names(extra: &BTreeMap<String, ModelSpec>) -> Vec<String> {
    table(extra).into_keys().collect()
}

fn table(extra: &BTreeMap<String, ModelSpec>) -> BTreeMap<String, ModelSpec> {
    let mut t: BTreeMap<String, ModelSpec> =
        toml::from_str(include_str!("models.toml")).expect("built-in models.toml is valid");
    t.extend(extra.clone());
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str) -> Model {
        model(name, &BTreeMap::new()).unwrap()
    }

    #[test]
    fn exact_counts_match_tiktoken() {
        let gpt = m("gpt-4o");
        assert!(gpt.exact);
        assert_eq!(gpt.count("hello world"), 2);
    }

    #[test]
    fn estimate_is_labelled() {
        let claude = m("claude");
        assert!(!claude.exact);
        assert_eq!(claude.count(&"a".repeat(35)), 10);
    }

    #[test]
    fn unicode_counts_chars_not_bytes() {
        assert_eq!(m("claude").count("😀😀😀😀😀😀😀"), 2);
    }

    #[test]
    fn context_percentage_over_100() {
        let p = m("gpt-4").percent(33_776);
        assert!((p - 412.3).abs() < 0.05, "{p}");
    }

    #[test]
    fn unknown_model_lists_names() {
        let e = model("gtp-4o", &BTreeMap::new()).err().unwrap();
        assert!(e.contains("gpt-4o") && e.contains("claude"), "{e}");
    }

    #[test]
    fn extra_models_override() {
        let spec = ModelSpec { context_window: 1_000_000, tokenizer: "estimate".into(), chars_per_token: Some(3.5) };
        let extra = BTreeMap::from([("claude".to_string(), spec)]);
        assert_eq!(model("claude", &extra).unwrap().context_window, 1_000_000);
    }
}
