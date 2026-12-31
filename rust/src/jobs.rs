//! A vez de cada análise. Todas dividem os mesmos motores: a que o usuário abriu por último passa à frente,
//! e as outras esperam ou aproveitam os motores que ela deixar livres.
use std::{
    cmp::Reverse,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::sync::oneshot;

static NEXT: AtomicU64 = AtomicU64::new(1);

/// A prioridade de uma análise. Pode mudar enquanto ela espera.
#[derive(Clone)]
pub struct Turn(Arc<AtomicU64>);

impl Turn {
    /// Atrás de todas, até o primeiro `raise`
    pub fn new() -> Self {
        Self(Arc::new(AtomicU64::new(0)))
    }

    /// Sempre à frente: um lance que o usuário acabou de jogar
    pub fn urgent() -> Self {
        Self(Arc::new(AtomicU64::new(u64::MAX)))
    }

    /// Passa à frente de todas as que já existem
    pub fn raise(&self) {
        self.0.store(NEXT.fetch_add(1, Ordering::Relaxed), Ordering::Relaxed);
    }

    pub fn rank(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

impl Default for Turn {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Queue(Mutex<Waiting>);

struct Waiting {
    free: usize,
    list: Vec<(Turn, oneshot::Sender<Slot>)>,
}

/// O direito de usar um motor. Ao ser solto, vai para o próximo da fila.
pub struct Slot(&'static Queue);

impl Queue {
    pub const fn new(slots: usize) -> Self {
        Self(Mutex::new(Waiting { free: slots, list: Vec::new() }))
    }

    /// Espera a vez. Para desistir, basta soltar o futuro.
    pub async fn wait(&'static self, turn: &Turn) -> Slot {
        let receiver = {
            let mut waiting = self.0.lock().expect("fila");
            if waiting.free > 0 {
                waiting.free -= 1;
                return Slot(self);
            }
            let (sender, receiver) = oneshot::channel();
            waiting.list.push((turn.clone(), sender));
            receiver
        };
        receiver.await.expect("a fila só solta quem ela atende")
    }

    #[cfg(test)]
    pub fn free(&self) -> usize {
        self.0.lock().unwrap().free
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let next = {
            let mut waiting = self.0.0.lock().expect("fila");
            // a de maior prioridade; no empate, a que chegou antes
            let first = waiting.list.iter().enumerate().max_by_key(|(i, (turn, _))| (turn.rank(), Reverse(*i))).map(|(i, _)| i);
            match first {
                Some(i) => waiting.list.remove(i).1,
                None => {
                    waiting.free += 1;
                    return;
                }
            }
        };
        // se ela desistiu, a vaga volta para cá e passa para a seguinte
        let _ = next.send(Slot(self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::poll;
    use std::{pin::pin, task::Poll};

    #[tokio::test]
    async fn atende_por_prioridade_e_pula_quem_desistiu() {
        static QUEUE: Queue = Queue::new(1);
        let (old, new, urgent) = (Turn::new(), Turn::new(), Turn::urgent());
        old.raise();
        new.raise();
        let slot = QUEUE.wait(&old).await;
        let mut first = pin!(QUEUE.wait(&old));
        let mut second = pin!(QUEUE.wait(&old));
        let mut newer = pin!(QUEUE.wait(&new));
        let mut gave_up = Box::pin(QUEUE.wait(&urgent));
        assert!(poll!(&mut first).is_pending() && poll!(&mut second).is_pending());
        assert!(poll!(&mut newer).is_pending() && poll!(&mut gave_up).is_pending());

        drop(gave_up);
        drop(slot);
        let Poll::Ready(slot) = poll!(&mut newer) else { panic!("a mais nova vem antes") };
        assert!(poll!(&mut first).is_pending());
        drop(slot);
        let Poll::Ready(slot) = poll!(&mut first) else { panic!("entre iguais, a que chegou antes") };
        drop(slot);
        drop(second.await);
        assert_eq!(QUEUE.free(), 1);
    }

    #[tokio::test]
    async fn vaga_entregue_a_quem_desiste_volta() {
        static QUEUE: Queue = Queue::new(1);
        let turn = Turn::new();
        let slot = QUEUE.wait(&turn).await;
        let mut waiting = Box::pin(QUEUE.wait(&turn));
        assert!(poll!(&mut waiting).is_pending());
        drop(slot); // a vaga já foi para `waiting`, que ainda não a pegou
        drop(waiting);
        assert_eq!(QUEUE.free(), 1);
    }
}
