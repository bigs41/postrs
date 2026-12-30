use std::sync::Arc;

use tokio::sync::Semaphore;

#[derive(Clone)]
pub struct RequestQueue {
    semaphore: Arc<Semaphore>,
}

impl RequestQueue {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
        }
    }

    pub async fn acquire(&self) -> tokio::sync::OwnedSemaphorePermit {
        self.semaphore
            .clone()
            .acquire_owned()
            .await
            .expect("semaphore closed")
    }
}