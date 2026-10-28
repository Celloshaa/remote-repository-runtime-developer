import { render } from 'solid-js/web';
import { App } from './app/App';
import { initializeUiDirection } from './app/direction';
import { initializeUiTheme } from './app/theme';
import './design/tokens.css';
import './design/commercial.css';

initializeUiDirection();
initializeUiTheme();

const root = document.getElementById('root');
if (!root) throw new Error('missing #root');
render(() => <App />, root);
