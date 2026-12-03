import type { JSX } from 'solid-js';

export type IconName =
  | 'home'
  | 'repositories'
  | 'browser'
  | 'capabilities'
  | 'learnings'
  | 'connection'
  | 'settings'
  | 'help'
  | 'menu'
  | 'search'
  | 'arrow'
  | 'check'
  | 'warning';

export function Icon(props: { name: IconName; size?: number; class?: string }): JSX.Element {
  const size = () => props.size ?? 20;
  const path = (): JSX.Element => {
    switch (props.name) {
      case 'home':
        return <><path d="M3.5 10.25 12 3.5l8.5 6.75"/><path d="M5.5 9.25V20h13V9.25"/><path d="M9.5 20v-6h5v6"/></>;
      case 'repositories':
        return <><path d="M4 5.5h6l2 2h8v11H4z"/><path d="M4 7.5V4h6l2 2"/></>;
      case 'browser':
        return <><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 8h18"/><path d="M7 6h.01M10 6h.01"/></>;
      case 'capabilities':
        return <><rect x="4" y="4" width="6" height="6" rx="1.5"/><rect x="14" y="4" width="6" height="6" rx="1.5"/><rect x="4" y="14" width="6" height="6" rx="1.5"/><path d="M17 14v6M14 17h6"/></>;
      case 'learnings':
        return <><path d="M5 4.5h10.5A2.5 2.5 0 0 1 18 7v12.5H7.5A2.5 2.5 0 0 1 5 17z"/><path d="M7.5 19.5A2.5 2.5 0 0 1 5 17V6.5A2 2 0 0 0 3 4.5"/><path d="M8.5 9h6M8.5 12.5h5"/></>;
      case 'connection':
        return <><path d="M8.5 15.5 5 19a3.54 3.54 0 0 1-5-5l4-4a3.54 3.54 0 0 1 5 0"/><path d="m15.5 8.5 3.5-3.5a3.54 3.54 0 0 1 5 5l-4 4a3.54 3.54 0 0 1-5 0" transform="translate(-4 -1)"/><path d="m8.5 12 7-7" transform="translate(0 3.5)"/></>;
      case 'settings':
        return <><circle cx="12" cy="12" r="3"/><path d="M19 13.5v-3l-2-.7a7 7 0 0 0-.7-1.7l.9-1.9-2.1-2.1-1.9.9a7 7 0 0 0-1.7-.7L10.5 2h-3l-.7 2.3a7 7 0 0 0-1.7.7l-1.9-.9-2.1 2.1.9 1.9a7 7 0 0 0-.7 1.7l-2 .7v3l2 .7a7 7 0 0 0 .7 1.7l-.9 1.9 2.1 2.1 1.9-.9a7 7 0 0 0 1.7.7l.7 2.3h3l.7-2.3a7 7 0 0 0 1.7-.7l1.9.9 2.1-2.1-.9-1.9a7 7 0 0 0 .7-1.7z" transform="translate(2.5 0) scale(.79)"/></>;
      case 'help':
        return <><circle cx="12" cy="12" r="9"/><path d="M9.7 9a2.4 2.4 0 1 1 3.8 2c-1 .7-1.5 1.1-1.5 2.5"/><path d="M12 17h.01"/></>;
      case 'menu':
        return <><path d="M4 7h16M4 12h16M4 17h16"/></>;
      case 'search':
        return <><circle cx="10.5" cy="10.5" r="6.5"/><path d="m15.5 15.5 4.5 4.5"/></>;
      case 'arrow':
        return <><path d="M5 12h14"/><path d="m14 7 5 5-5 5"/></>;
      case 'check':
        return <path d="m5 12 4 4L19 6"/>;
      case 'warning':
        return <><path d="M12 3 2.8 20h18.4z"/><path d="M12 9v5M12 17.5h.01"/></>;
    }
  };

  return (
    <svg
      class={props.class}
      aria-hidden="true"
      width={size()}
      height={size()}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      {path()}
    </svg>
  );
}
