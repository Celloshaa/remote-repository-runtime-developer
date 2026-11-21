import { SLUG_PATTERN } from '../types/contract';
const SLUG_RE = new RegExp(SLUG_PATTERN);
export function isSlug(value: string): boolean { return SLUG_RE.test(value); }
export function managedPath(slug: string): string {
  if (!isSlug(slug)) throw new Error('invalid Runner slug');
  return `/r/${slug}`;
}
