//! ProcessCompletedHandler: ProcessCompleted -> mark instance completed, persist.

use async_trait::async_trait;
use bpm_engine_core::{EngineEvent, InstanceState};
use tracing::info;

use super::handler::{EngineContext, EventHandler};

/// Handler that marks a process instance as completed when all tokens reach terminal states.
pub struct ProcessCompletedHandler;

#[async_trait]
impl EventHandler for ProcessCompletedHandler {
    async fn handle(&self, event: &EngineEvent, ctx: &mut EngineContext) -> Vec<EngineEvent> {
        self.try_handle(event, ctx).await.unwrap_or_else(|error| {
            tracing::error!(%error, "process persistence failed");
            vec![]
        })
    }

    async fn try_handle(
        &self,
        event: &EngineEvent,
        ctx: &mut EngineContext,
    ) -> Result<Vec<EngineEvent>, crate::RuntimeError> {
        let EngineEvent::ProcessCompleted(p) = event else {
            return Ok(vec![]);
        };
        let instance_id = &p.instance_id;
        let process_store = &ctx.process_store;
        let mut instance = process_store
            .load(instance_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("unknown process instance {}", instance_id))?;
        instance.state = InstanceState::Completed;
        process_store.save(&instance).await?;
        info!(instance_id = %instance_id, "process completed");
        Ok(vec![])
    }
}
