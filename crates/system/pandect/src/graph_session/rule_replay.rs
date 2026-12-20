use super::{GraphSession, PinnedView, SessionError, pretty_bytes, read};
use crate::slot_guard::{self, Outcome, SlotBackend};
use mere::dataset::{DerivedKey, IndexedDataset};
use mere::rules::{
    EvalOptions, RuleEvalError, RuleReplayContext, ValidatedRuleSet,
    materialize_replay_with_options, materialize_with_options,
};
use mere::session::SessionGraph;

impl<B: SlotBackend, G: SessionGraph> GraphSession<B, G> {
    pub async fn materialize_pin_rules(
        &self,
        pin: &PinnedView<G>,
        rules: &ValidatedRuleSet,
        options: &EvalOptions,
    ) -> Result<(DerivedKey, IndexedDataset), SessionError> {
        if pin.session() != self.id() || self.revision_at(pin.cursor())?.digest != pin.digest() {
            return Err(SessionError::Validation(
                "rule pin belongs to another journal revision".into(),
            ));
        }
        let key = DerivedKey {
            cursor: pin.cursor(),
            rule_digest: rules.digest().0,
        };
        let mut data = pin.dataset().clone();
        let evaluation_error = |error: RuleEvalError| SessionError::Validation(error.to_string());
        if !rules.requires_replay_context() {
            materialize_with_options(&mut data, key, rules, options).map_err(evaluation_error)?;
            return Ok((key, data));
        }
        let slot = self.keys.at(&format!(
            "rule-replay/{}-{}.json",
            pin.cursor().0,
            pin.digest()
        ));
        let mut apply = |context: &RuleReplayContext| {
            materialize_replay_with_options(&mut data, key, rules, context, options)
                .map_err(evaluation_error)
        };
        if let Some(context) = read::<_, RuleReplayContext>(&self.slots, &slot).await? {
            apply(&context)?;
            return Ok((key, data));
        }
        self.ensure_writable()?;
        let context = RuleReplayContext::capture();
        apply(&context)?;
        let encoded = pretty_bytes(&context)?;
        if slot_guard::replace(self.backend(), &slot, None, &encoded).await? == Outcome::Conflict {
            let winner = read(&self.slots, &slot).await?.ok_or_else(|| {
                SessionError::Corrupt(format!(
                    "{slot}: the first evaluation's replay record disappeared"
                ))
            })?;
            apply(&winner)?;
        }
        Ok((key, data))
    }
}
