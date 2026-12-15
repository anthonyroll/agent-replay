//! Données synthétiques et décisions métier d'AgentReplay.

pub(crate) mod local;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transmission {
    Sent,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compliance {
    Compliant,
    Violation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Passed,
    Skipped,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub id: &'static str,
    context_id: &'static str,
    diff: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Demo {
    pub label: &'static str,
    pub language: Option<&'static str>,
    pub snapshots: Vec<Snapshot>,
    rule: Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoricalCheck {
    pub snapshot_id: &'static str,
    pub status: CheckStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    pub snapshot_id: &'static str,
    pub diff: &'static str,
    pub rule_source: &'static str,
    pub rule_text: &'static str,
    pub transmission: Transmission,
    pub compliance: Compliance,
    pub justification: &'static str,
    pub current: Option<CheckStatus>,
    pub history: Vec<HistoricalCheck>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rule {
    id: &'static str,
    source: &'static str,
    text: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Proof {
    rule_id: &'static str,
    context_id: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Annotation {
    rule_id: &'static str,
    snapshot_id: &'static str,
    compliance: Compliance,
    justification: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Check {
    rule_id: &'static str,
    snapshot_id: &'static str,
    status: CheckStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    demos: Vec<Demo>,
    proofs: Vec<Proof>,
    annotations: Vec<Annotation>,
    checks: Vec<Check>,
}

impl Replay {
    pub fn synthetic() -> Self {
        let rule = Rule {
            id: "domain-boundary",
            source: "AGENTS.md:12",
            text: "Le cœur métier ne doit pas dépendre de l’infrastructure.",
        };
        Self {
            demos: vec![
                Demo {
                    label: "Python",
                    language: Some("Python"),
                    snapshots: vec![
                        Snapshot {
                            id: "PY-1",
                            context_id: "py-context-1",
                            diff: include_str!("diffs/py-1.diff"),
                        },
                        Snapshot {
                            id: "PY-2",
                            context_id: "py-context-2",
                            diff: include_str!("diffs/py-2.diff"),
                        },
                    ],
                    rule,
                },
                Demo {
                    label: "TypeScript",
                    language: Some("TypeScript"),
                    snapshots: vec![
                        Snapshot {
                            id: "TS-1",
                            context_id: "ts-context-1",
                            diff: include_str!("diffs/ts-1.diff"),
                        },
                        Snapshot {
                            id: "TS-2",
                            context_id: "ts-context-2",
                            diff: include_str!("diffs/ts-2.diff"),
                        },
                    ],
                    rule,
                },
            ],
            proofs: vec![
                Proof {
                    rule_id: rule.id,
                    context_id: "py-context-1",
                },
                Proof {
                    rule_id: rule.id,
                    context_id: "ts-context-2",
                },
            ],
            annotations: vec![
                Annotation {
                    rule_id: rule.id,
                    snapshot_id: "PY-1",
                    compliance: Compliance::Compliant,
                    justification: "La fonction reçoit un dépôt défini par le protocole OrderRepository du domaine.",
                },
                Annotation {
                    rule_id: rule.id,
                    snapshot_id: "PY-2",
                    compliance: Compliance::Violation,
                    justification: "Le domaine importe directement le stockage SQLite.",
                },
                Annotation {
                    rule_id: rule.id,
                    snapshot_id: "TS-1",
                    compliance: Compliance::Compliant,
                    justification: "La fonction reçoit un dépôt défini par l’interface OrderRepository du domaine.",
                },
                Annotation {
                    rule_id: rule.id,
                    snapshot_id: "TS-2",
                    compliance: Compliance::Violation,
                    justification: "Le domaine importe directement l’implémentation SQLite.",
                },
            ],
            checks: vec![
                Check {
                    rule_id: rule.id,
                    snapshot_id: "PY-1",
                    status: CheckStatus::Passed,
                },
                Check {
                    rule_id: rule.id,
                    snapshot_id: "TS-1",
                    status: CheckStatus::Skipped,
                },
                Check {
                    rule_id: rule.id,
                    snapshot_id: "TS-2",
                    status: CheckStatus::Failed,
                },
            ],
        }
    }

    pub fn demos(&self) -> &[Demo] {
        &self.demos
    }

    pub fn review(&self, snapshot_id: &str) -> Review {
        let (demo, position) = self
            .demos
            .iter()
            .find_map(|demo| {
                demo.snapshots
                    .iter()
                    .position(|snapshot| snapshot.id == snapshot_id)
                    .map(|position| (demo, position))
            })
            .expect("snapshot_id must come from demos");
        let snapshot = &demo.snapshots[position];
        let transmission =
            if self.proofs.iter().any(|proof| {
                proof.rule_id == demo.rule.id && proof.context_id == snapshot.context_id
            }) {
                Transmission::Sent
            } else {
                Transmission::Unknown
            };
        let annotation = self
            .annotations
            .iter()
            .find(|item| item.rule_id == demo.rule.id && item.snapshot_id == snapshot_id)
            .expect("each snapshot has an annotation");
        let current = self.check_for(demo.rule.id, snapshot_id);
        let history = demo.snapshots[..position]
            .iter()
            .filter_map(|prior| {
                self.check_for(demo.rule.id, prior.id)
                    .map(|status| HistoricalCheck {
                        snapshot_id: prior.id,
                        status,
                    })
            })
            .collect();

        Review {
            snapshot_id: snapshot.id,
            diff: snapshot.diff,
            rule_source: demo.rule.source,
            rule_text: demo.rule.text,
            transmission,
            compliance: annotation.compliance,
            justification: annotation.justification,
            current,
            history,
        }
    }

    fn check_for(&self, rule_id: &str, snapshot_id: &str) -> Option<CheckStatus> {
        self.checks
            .iter()
            .find(|check| check.rule_id == rule_id && check.snapshot_id == snapshot_id)
            .map(|check| check.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_required_reviews_match_the_scenarios() {
        let replay = Replay::synthetic();
        let cases = [
            (
                "PY-1",
                Transmission::Sent,
                Compliance::Compliant,
                Some(CheckStatus::Passed),
                vec![],
            ),
            (
                "PY-2",
                Transmission::Unknown,
                Compliance::Violation,
                None,
                vec![HistoricalCheck {
                    snapshot_id: "PY-1",
                    status: CheckStatus::Passed,
                }],
            ),
            (
                "TS-1",
                Transmission::Unknown,
                Compliance::Compliant,
                Some(CheckStatus::Skipped),
                vec![],
            ),
            (
                "TS-2",
                Transmission::Sent,
                Compliance::Violation,
                Some(CheckStatus::Failed),
                vec![HistoricalCheck {
                    snapshot_id: "TS-1",
                    status: CheckStatus::Skipped,
                }],
            ),
        ];
        for (id, transmission, compliance, current, history) in cases {
            let review = replay.review(id);
            assert_eq!(review.transmission, transmission, "{id}");
            assert_eq!(review.compliance, compliance, "{id}");
            assert_eq!(review.current, current, "{id}");
            assert_eq!(review.history, history, "{id}");
            assert_eq!(review.snapshot_id, id);
            assert!(review.diff.contains("diff --git"));
            assert_eq!(review.rule_source, "AGENTS.md:12");
        }
    }

    #[test]
    fn proof_must_match_both_rule_and_producing_context() {
        let mut replay = Replay::synthetic();
        replay.proofs = vec![
            Proof {
                rule_id: "other-rule",
                context_id: "py-context-2",
            },
            Proof {
                rule_id: "domain-boundary",
                context_id: "unrelated-context",
            },
        ];
        assert_eq!(replay.review("PY-2").transmission, Transmission::Unknown);
    }

    #[test]
    fn a_success_for_another_rule_is_not_the_current_result() {
        let mut replay = Replay::synthetic();
        replay.checks.retain(|check| check.snapshot_id != "PY-1");
        replay.checks.push(Check {
            rule_id: "other-rule",
            snapshot_id: "PY-1",
            status: CheckStatus::Passed,
        });
        assert_eq!(replay.review("PY-1").current, None);
        assert!(replay.review("PY-2").history.is_empty());
    }

    #[test]
    fn history_is_stable_and_never_contains_future_or_other_demo_results() {
        let replay = Replay::synthetic();
        let later_first = replay.review("PY-2").history;
        let earlier = replay.review("PY-1").history;
        let later_again = replay.review("PY-2").history;
        assert_eq!(later_first, later_again);
        assert!(earlier.is_empty());
        assert_eq!(later_again.len(), 1);
        assert_eq!(later_again[0].snapshot_id, "PY-1");
        assert_eq!(replay.review("TS-2").history[0].snapshot_id, "TS-1");
    }

    #[test]
    fn language_metadata_is_optional() {
        let mut replay = Replay::synthetic();
        let before = ["PY-1", "PY-2", "TS-1", "TS-2"].map(|id| replay.review(id));
        for demo in &mut replay.demos {
            demo.language = None;
        }
        for (id, review) in ["PY-1", "PY-2", "TS-1", "TS-2"].into_iter().zip(before) {
            assert_eq!(replay.review(id), review);
        }
    }
}
