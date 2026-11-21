import { managedPath } from '../app/environment';
export interface OwnerCredential { id: string; provider: string; label: string; value: string }
export interface OwnerCredentialSnapshot { entries: OwnerCredential[] }
export type CredentialMutation =
  | { action:'save'; id:string; provider:string; label:string; value:string }
  | { action:'remove'; id:string }
  | { action:'save_cloudflare_primary'; account_id:string; api_token:string }
  | { action:'replace_cloudflare_backups'; backups:Array<{account_id:string;api_token:string}> }
  | { action:'import_legacy'; directory:string };
export async function ownerCredentials(runner: string, mutation?: CredentialMutation): Promise<OwnerCredentialSnapshot> {
  const response=await fetch(`${managedPath(runner)}/credentials`,{
    credentials:'same-origin',cache:'no-store',
    ...(mutation?{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(mutation)}:{}),
  });
  const body=await response.json() as OwnerCredentialSnapshot & {error?:string};
  if (!response.ok || !Array.isArray(body.entries)) throw new Error(body.error??'Owner credentials are temporarily unavailable. Try again.');
  return body;
}
