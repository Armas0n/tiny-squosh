import { render } from 'solid-js/web';
import { ErrorBoundary } from 'solid-js';
import App from './App';
import './styles.css';

render(
  () => (
    <ErrorBoundary
      fallback={
        <main class="startup-error">
          <h1>Let’s reconnect your workspace.</h1>
          <p>Your local images are saved. Reload TinySquosh to continue.</p>
          <button class="button primary" onClick={() => location.reload()}>
            Reload workspace
          </button>
        </main>
      }
    >
      <App />
    </ErrorBoundary>
  ),
  document.getElementById('root')!,
);
