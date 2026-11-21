# Windows 10 installation and startup repair, 2.4.12

Scope: close/reopen, saved Developer proxy settings, and personal Windows 10 installation. MCP tool annotations and the selected Xray profile are preserved.

Observed on Arsham:

- Cloudflared was already installed and managed by the Agent. Installing an additional Windows tunnel service was unnecessary.
- The current tunnel and published route were correct. Xray sniffing without RouteOnly replaced the edge destination with the tunnel TLS SNI. The user enabled RouteOnly. Restoring Developer's saved Manual proxy and reconnecting then produced an online public MCP check (HTTP 200).
- Desktop shutdown synchronously waited on asynchronous operations from its UI thread. Shutdown now runs through the cancellable window closing event and awaits completion before releasing the single-instance registration.
- Desktop account validation, connection profiles and onboarding helpers did not consistently use the saved proxy. Remote clients now read the canonical instance network settings; local Agent HTTP bypasses proxies. Helper environment projection is process-local and does not change Windows/user proxy configuration.
- Saving changed network settings did not reconnect the running tunnel. It now reconnects after an effective settings or credential change while retaining repository leases.
- Personal bootstrap rejected an uppercase Windows username, and suppressed installer bootstrap failures could leave an inactive installation. Bootstrap normalizes the child username, explicitly provisions and activates the target release, installs the complete offline component catalog, and checks the resulting generation and public MCP readiness.
- Personal installer scripts contained old version, signing thumbprint and build-machine paths. The new media uses its release metadata and supplied signing/compiler paths, includes the required bootstrap helpers, and retains existing target network settings. Fresh personal installations can seed saved network preferences without importing Runner/tunnel identity.

Unchanged signed component bundles and their catalog are reused for this core update. The original publisher private key was absent from the supplied toolchain; this machine's 2.4.12 build uses a newly created local code-signing certificate, rather than claiming the original publisher signature.

Verification evidence and build logs are retained beside the source in `build-2.4.12`. No server or Xray profile changes are part of this repair.
