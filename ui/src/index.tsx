import { render } from 'solid-js/web';
import { App } from './app/App';
import { initializeUiDirection } from './app/direction';
import { initializeUiTheme } from './app/theme';
import './design/tokens.css';
import './design/commercial.css';

initializeUiDirection();
initializeUiTheme();

if ('serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
  });
}

const root = document.getElementById('root');
if (!root) throw new Error('missing #root');
render(() => <App />, root);
