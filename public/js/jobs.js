// Fila das análises de partidas. Todas dividem o mesmo motor, uma busca por vez, e continuam quando
// o usuário sai da tela. A primeira da fila (a última que ele abriu) tem a preferência; as outras esperam.
import { analyzeGame } from './analysis.js';

const JOB_TAG = 'partida';
const CANCELLED = Symbol('análise cancelada');

export class AnalysisQueue {
  // getEngine(kind): motor pronto para uso; onChange(job): o andamento mudou; onFinish(job): terminou ou falhou
  constructor({ getEngine, dropEngine, onChange, onFinish }) {
    Object.assign(this, { getEngine, dropEngine, onChange, onFinish });
    this.jobs = []; // inclui as que terminaram fora da tela e ainda não foram vistas
    this.searching = null; // análise que está usando o motor agora
    this.waiters = [];
  }

  find(key) {
    return this.jobs.find((j) => j.key === key);
  }

  first() {
    return this.jobs.find((j) => j.status === 'running');
  }

  add({ key, game, kind, depth, username, fromProfile }) {
    const job = { key, game, kind, depth, username, fromProfile, status: 'running', done: 0, total: game.plies.length + 1, ms: 0, engine: null };
    this.jobs.unshift(job);
    this.interruptOthers(job);
    this.run(job);
    return job;
  }

  prioritize(job) {
    if (job.status !== 'running' || this.first() === job) return;
    this.jobs = [job, ...this.jobs.filter((j) => j !== job)];
    this.interruptOthers(job);
    this.wake();
  }

  // Cancela uma análise em andamento ou tira da lista uma que já terminou
  remove(job) {
    this.jobs = this.jobs.filter((j) => j !== job);
    if (job.status === 'running') {
      job.status = 'cancelled';
      if (this.searching === job && job.engine) job.engine.stop(JOB_TAG);
    }
    this.wake();
    this.onChange(job);
  }

  // Quem perdeu a preferência larga a posição atual e a refaz quando chegar a sua vez
  interruptOthers(job) {
    const other = this.searching;
    if (!other || other === job) return;
    other.interrupted = true;
    if (other.engine) other.engine.stop(JOB_TAG);
  }

  wake() {
    for (const fn of this.waiters.splice(0)) fn();
  }

  async run(job) {
    try {
      const engine = { analyse: (fen, depth) => this.search(job, fen, depth) };
      await analyzeGame(job.game, engine, job.depth, (done) => {
        job.done = done;
        this.onChange(job);
      });
      if (job.status !== 'running') return;
      job.status = 'done';
    } catch (err) {
      if (err === CANCELLED) return;
      console.error(err);
      job.status = 'error';
      job.error = err.message;
    }
    this.wake();
    this.onFinish(job);
    this.onChange(job);
  }

  async search(job, fen, depth) {
    for (;;) {
      while (job.status === 'running' && (this.searching || this.first() !== job))
        await new Promise((resolve) => this.waiters.push(resolve));
      if (job.status !== 'running') throw CANCELLED;

      this.searching = job;
      job.interrupted = false;
      let result = null;
      try {
        const engine = (job.engine = await this.getEngine(job.kind));
        if (job.status === 'running' && !job.interrupted) {
          const started = performance.now();
          result = await this.guarded(engine, () => engine.analyse(fen, depth, JOB_TAG));
          job.ms += performance.now() - started;
        }
      } finally {
        this.searching = null;
        this.wake();
      }
      if (job.status !== 'running') throw CANCELLED;
      if (result && !job.interrupted) return result;
    }
  }

  // Se o motor cair no meio da busca, a análise falha em vez de esperar para sempre
  async guarded(engine, search) {
    try {
      return await new Promise((resolve, reject) => {
        engine.onFail = reject;
        if (engine.failed) reject(engine.failed);
        else search().then(resolve, reject);
      });
    } catch (err) {
      this.dropEngine();
      throw err;
    } finally {
      engine.onFail = null;
    }
  }
}
