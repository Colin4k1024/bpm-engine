use async_trait::async_trait;
use bpm_engine_adapter_memory::{MemoryRepo, ProcessDefStore};
use bpm_engine_core::{payloads, EngineEvent, InstanceState, ProcessDefinition, ProcessInstance};
use bpm_engine_runtime::{
    BpmEngine, EngineContext, EventHandler, ProcessCompletedHandler, ProcessStartHandler,
};
use bpm_engine_storage::ProcessInstanceStore;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

struct Store {
    inner: MemoryRepo,
    fail: AtomicBool,
}

#[async_trait]
impl ProcessInstanceStore for Store {
    async fn save(&self, instance: &ProcessInstance) -> anyhow::Result<()> {
        if self.fail.swap(false, Ordering::SeqCst) {
            anyhow::bail!("injected save failure");
        }
        self.inner.save(instance).await
    }
    async fn load(&self, id: &str) -> anyhow::Result<Option<ProcessInstance>> {
        self.inner.load(id).await
    }
    async fn list_running(&self, tenant: Option<&str>) -> anyhow::Result<Vec<String>> {
        self.inner.list_running(tenant).await
    }
    async fn list_all(&self, tenant: Option<&str>) -> anyhow::Result<Vec<String>> {
        self.inner.list_all(tenant).await
    }
    async fn list_page(
        &self,
        tenant: Option<&str>,
        offset: u64,
        limit: u64,
    ) -> anyhow::Result<Vec<String>> {
        self.inner.list_page(tenant, offset, limit).await
    }
    async fn find_idempotency_key(
        &self,
        key: &str,
        tenant: Option<&str>,
    ) -> anyhow::Result<Option<String>> {
        self.inner.find_idempotency_key(key, tenant).await
    }
    async fn save_idempotency_key(
        &self,
        key: &str,
        tenant: Option<&str>,
        id: &str,
    ) -> anyhow::Result<()> {
        self.inner.save_idempotency_key(key, tenant, id).await
    }
}

struct Observer(Arc<AtomicBool>);

#[async_trait]
impl EventHandler for Observer {
    async fn handle(&self, event: &EngineEvent, _: &mut EngineContext) -> Vec<EngineEvent> {
        if matches!(event, EngineEvent::TokenArrived(_)) {
            assert!(!self.0.swap(true, Ordering::SeqCst));
        }
        vec![]
    }
}

#[tokio::test]
async fn failed_start_and_completion_stop_dispatch_and_allow_explicit_retry() {
    let store = Arc::new(Store {
        inner: MemoryRepo::new(),
        fail: AtomicBool::new(true),
    });
    let defs = Arc::new(ProcessDefStore::new());
    defs.register(
        ProcessDefinition {
            id: "order",
            start: "start",
            boundary_events: Default::default(),
            nodes: Default::default(),
        },
        None,
    );
    let mut ctx = EngineContext::builder(store.clone(), Arc::new(MemoryRepo::new()), defs).build();
    let seen = Arc::new(AtomicBool::new(false));
    let engine = BpmEngine::new(vec![
        Box::new(ProcessStartHandler),
        Box::new(ProcessCompletedHandler),
        Box::new(Observer(seen.clone())),
    ]);
    let start = EngineEvent::ProcessStarted(payloads::ProcessStarted {
        instance_id: "one".into(),
        process_id: "order".into(),
        initial_variables: None,
    });
    let err = engine
        .try_run_async(start.clone(), &mut ctx)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("injected save failure"));
    assert!(store.load("one").await.unwrap().is_none());
    assert!(!seen.load(Ordering::SeqCst));
    engine.try_run_async(start, &mut ctx).await.unwrap();
    assert!(seen.load(Ordering::SeqCst));
    let done = EngineEvent::ProcessCompleted(payloads::ProcessCompleted {
        instance_id: "one".into(),
    });
    store.fail.store(true, Ordering::SeqCst);
    let err = engine
        .try_run_async(done.clone(), &mut ctx)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("injected save failure"));
    assert!(matches!(
        store.load("one").await.unwrap().unwrap().state,
        InstanceState::Running
    ));
    engine.try_run_async(done, &mut ctx).await.unwrap();
    assert!(matches!(
        store.load("one").await.unwrap().unwrap().state,
        InstanceState::Completed
    ));
}
