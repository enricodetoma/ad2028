/// <reference lib="webworker" />
/** Web Worker entry: owns the engine so AI turns never block the UI thread. */
import { GameHost, type Request } from './session';

const host = new GameHost();

self.addEventListener('message', (e: MessageEvent<{ id: number; req: Request }>) => {
  void host.handle(e.data.req).then((response) => {
    self.postMessage({ id: e.data.id, response });
  });
});
