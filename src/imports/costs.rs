use super::stats::Metric;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Cost {
    pub count: u64,
    pub tokens: Metric,
    pub bytes: Metric,
}

impl Cost {
    pub(super) fn record(&mut self, tokens: Option<u64>, bytes: Option<u64>) {
        self.count += 1;
        for (total, amount) in [(&mut self.tokens, tokens), (&mut self.bytes, bytes)] {
            if let Some(value) = amount {
                total.add(value)
            } else {
                total.partial = true
            }
        }
    }

    fn supplement(&mut self, other: Self) {
        if self.count == 0 {
            *self = other;
        } else if other.count > 0 {
            // Les deux sources peuvent décrire les mêmes opérations.
            for (native, export) in [
                (&mut self.tokens, other.tokens),
                (&mut self.bytes, other.bytes),
            ] {
                if native.value.is_none() && export.value.is_some() {
                    *native = export;
                }
                native.partial |= self.count != other.count
                    || (export.value.is_some() && native.value != export.value);
            }
        }
    }
}

#[derive(Default, Debug, serde::Serialize, serde::Deserialize)]
struct Output {
    tokens: Option<u64>,
    bytes: Option<u64>,
    saved: Option<u64>,
}

#[derive(Default, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Costs {
    pub skills: Cost,
    pub compact: Cost,
    pub outputs: Cost,
    pub billed: Metric,
    pub rtk: Metric,
    pending: BTreeMap<String, Output>,
}

impl Costs {
    pub(super) fn output(&mut self, id: Option<&str>, fields: &Value, content: Option<&str>) {
        let bytes = content.map(|s| s.len() as u64);
        let tokens = fields["outputTokens"]
            .as_u64()
            .or_else(|| fields["output_tokens"].as_u64());
        let saved = fields["rtk"]["saved_tokens"]
            .as_u64()
            .or_else(|| fields["rtk"]["savedTokens"].as_u64())
            .or_else(|| fields["rtkSavedTokens"].as_u64());
        self.output_measures(id, tokens, bytes, saved);
    }

    pub(super) fn output_measures(
        &mut self,
        id: Option<&str>,
        tokens: Option<u64>,
        bytes: Option<u64>,
        saved: Option<u64>,
    ) {
        if bytes.is_none() && tokens.is_none() && saved.is_none() {
            return;
        }
        if let Some(id) = id {
            // Une fin de commande et la réponse de l'outil peuvent se compléter.
            let entry = self.pending.entry(id.into()).or_default();
            for (prev, new, metric) in [
                (&mut entry.tokens, tokens, &mut self.outputs.tokens),
                (&mut entry.bytes, bytes, &mut self.outputs.bytes),
                (&mut entry.saved, saved, &mut self.rtk),
            ] {
                if prev.is_none() {
                    *prev = new;
                } else if new.is_some() && *prev != new {
                    metric.partial = true;
                }
            }
            return;
        }
        self.outputs.record(tokens, bytes);
        if let Some(saved) = saved {
            self.rtk.add(saved);
        }
    }

    fn flush(&mut self) {
        for output in std::mem::take(&mut self.pending).into_values() {
            self.output_measures(None, output.tokens, output.bytes, output.saved);
        }
    }

    pub(super) fn billing(&mut self, tokens: Option<u64>) {
        if let Some(value) = tokens {
            self.billed.add(value);
        } else {
            self.billed.partial = true;
        }
    }

    pub(super) fn supplement(&mut self, mut other: Self) {
        if self.outputs.count == 0 && other.outputs.count == 0 {
            for (id, output) in other.pending {
                self.output_measures(Some(&id), output.tokens, output.bytes, output.saved);
            }
            self.outputs.bytes.partial |= other.outputs.bytes.partial;
            self.outputs.tokens.partial |= other.outputs.tokens.partial;
            self.rtk.partial |= other.rtk.partial;
        } else {
            // Une sortie sans identifiant peut recouvrir un appel de l’autre source.
            self.flush();
            other.flush();
            self.outputs.supplement(other.outputs);
        }
        self.skills.supplement(other.skills);
        self.compact.supplement(other.compact);
        for (native, export) in [(&mut self.billed, other.billed), (&mut self.rtk, other.rtk)] {
            if native.value.is_none() && export.value.is_some() {
                *native = export
            } else if export.value.is_some() && native.value != export.value {
                native.partial = true
            }
        }
    }

    pub(super) fn finish(&mut self, incomplete: bool) {
        self.flush();
        if incomplete {
            for cost in [&mut self.skills, &mut self.compact, &mut self.outputs] {
                cost.tokens.partial = true;
                cost.bytes.partial = true;
            }
            self.billed.partial = true;
            self.rtk.partial = true;
        }
    }
}

pub(super) fn token_sum(input: Option<u64>, output: Option<u64>) -> Option<u64> {
    input?.checked_add(output?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn joins_metadata_for_one_output_even_across_sources_and_drops_text() {
        let mut costs = Costs::default();
        costs.output(Some("a"), &json!({}), Some("Échantillon"));
        costs.output(Some("a"), &json!({"output_tokens":5}), None);
        let mut spans = Costs::default();
        spans.output_measures(Some("a"), Some(5), None, Some(12));
        spans.output_measures(Some("b"), Some(2), Some(8), Some(1));
        costs.supplement(spans);
        costs.finish(false);
        assert_eq!(costs.outputs.count, 2);
        assert_eq!(costs.outputs.bytes, Metric::new(20, false));
        assert_eq!(costs.outputs.tokens, Metric::new(7, false));
        assert_eq!(costs.rtk, Metric::new(13, false));
        assert_eq!(costs.billed.value, None);
        assert!(!format!("{costs:?}").contains("Échantillon"));
    }

    #[test]
    fn incomplete_counts_do_not_change_billing_and_duplicate_costs_are_not_added() {
        let mut costs = Costs::default();
        costs.skills.record(Some(12), Some(6));
        costs.compact.record(Some(15), None);
        costs.output_measures(Some("a"), None, Some(15), Some(30));
        costs.output_measures(Some("b"), Some(5), Some(9), None);
        costs.billing(Some(10));
        costs.billing(None);
        let mut spans = Costs::default();
        spans.skills.record(Some(12), None);
        spans.compact.record(Some(16), None);
        costs.supplement(spans);
        costs.finish(false);
        assert_eq!(costs.skills.tokens, Metric::new(12, false));
        assert_eq!(costs.compact.tokens, Metric::new(15, true));
        assert_eq!(costs.outputs.tokens, Metric::new(5, true));
        assert_eq!(costs.rtk.value, Some(30));
        assert_eq!(costs.billed, Metric::new(10, true));
    }
}
