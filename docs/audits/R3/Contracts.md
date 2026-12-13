# R3 · Contract freeze proposal
For review only. These are logical types for the Rust → Tauri → Svelte boundary. The wire stays unchanged in SL-01. Unsupported evidence remains unknown. Existing service authorization always wins.

## Current seam
Under crates/softlock-app/src-tauri/src, client.rs OwnerView already allows absent state. locked() serves as a conservative deny guard. lib.rs OwnerViewDto and view_dto around 126 and owner.rs ViewEvent around 845 conflate that guard with positive state. perform_lock around 550 synthesizes Locked on a failed refresh after acceptance. watch_states around 1543 handles subscription and fallback. See softlock-service/src/windows.rs 2638–2710 and authority.rs GetStatus. The response timestamp changes on read. It cannot establish a self-test or continuous coverage.

## Required vocabulary
```ts
type Phase = 'Unlocked'|'Arming'|'Locked'|'Unlocking'|'FailingClosed'|'OsLocked'|'Recovering'
type Observation<T> = {kind:'known',value:T,observedAt:string,source:'status'|'event'|'local'|'probe'}
  | {kind:'unknown',reason:'pending'|'busy'|'unreachable'|'expired'|'malformed'|'unsupported'|'failed'}
type Stamp = {epoch:string,seq:number}
type Capability = Observation<'available'|'unavailable'|'degraded'>
type Action = 'start'|'windowsLock'|'edit'|'setup'|'recheck'|'reveal'|'export'|'quit'
type Access = {allowed:true}|{allowed:false,reasonId:string}
type Presentation = Stamp & {
  transport:'connecting'|'connected'|'busy'|'unavailable',
  phase:Observation<Phase>, responseAt:string|null, serviceBuild:Observation<string>,
  coverage:{input:Capability,displays:Capability,sessionRef:string|null},
  restoration:Observation<'clear'|'pending'|'failed'>,
  actions:Record<Action,Access>, statusId:string, detailId:string|null
}
type Effective<T> = {revision:string, values:T}
type Draft<T> = {base:Effective<T>, changes:Partial<T>}
type Request<T> = {id:string,epoch:string,baseRevision:string,payload:T}
type Receipt<T> = {id:string,epoch:string} & (
  {result:'applied',effective:Effective<T>} | {result:'conflict',incoming:Effective<T>}
  | {result:'queued'|'cancelled'|'denied'|'failed'|'indeterminate',reasonId:string})
type Method = {key:'hello'|'password'|'pin',enabled:boolean,enrolled:Observation<boolean>,
  usable:Capability,preferred:boolean,reasonId:string|null}
```

1. **Single writer.** Subscribe before initial snapshot. Owner emits complete immutable Presentation for snapshot and change with same semantics. Owner assigns monotonically increasing seq within connection epoch, never on receipt of already superseded work. Capture epoch, sequence and request identity at dispatch. Reject late completions on any invalidation, resync if needed. Only native connection lifecycle opens a new epoch. Reset on session switch, disconnect, suspend or owner restart. Cancel listeners and timers on quit. Missing event fields invalidate dependent claims. No automatic replay of mutations.
2. **Freshness.** On Busy, transport loss, invalid frame or read deadline publish unknown immediately. While showing a live claim require current observations through a bounded native lease. Proposed ceiling 10 s with one refresh in flight at 5 s if events provide no fresh evidence. Measure IPC cost and obtain service-owner agreement before enabling. Use monotonic time. Never extend coverage by reading stale values. Until the service attests matching session, current input enforcement and all current displays, Locked earns only “Service reports locked · coverage unverified” and a stay reminder. A display change invalidates coverage. Evidence of software accessibility is a separate claim. No browser timer certifies success.
3. **Projection.** Apply [state table](../../development/assignments/SL-01.md) to window, tooltip, menu and setup. Only confirmed current Unlocked plus loaded policy, viable method, required consent, cleared restoration and existing guards permit Start. Unavailable evidence blocks dependent actions. Keep support accessible. Dirty form prevents starting from that form. Tray follows effective policy and never commits drafts. Windows lock has an independent native eligibility check. Actions are presentation hints. Revalidate in native/service handlers. Never send a web unlock command.
4. **Settings.** T is existing validated config excluding secrets. Revision covers effective policy including update choices. Preserve omitted fields. Compute field diff against base. On conflict compare base, draft and incoming, explicitly resolve each overlap, rebase and require a new Apply and any renewed confirmation. Cancellation and failure keep draft. Timeout requests fresh effective state with unresolved outcome. Acknowledgement, local startup and actual registration have separate readbacks. Startup uses its own versioned local observation. No defaults after failed reads.
5. **Receipts.** Match operation ID, epoch and expected result to initiating view. Queued shows pending. Only applied with matching readback yields saved. Guided real test additionally requires the same test’s verified active transition, authorized return and restoration. Export needs completed local write. No success on initial idle, delayed unrelated event or dialog close.
6. **Secrets.** PIN reveal uses a private, one-use native response bound to owner, window, epoch and reveal intent, never Presentation, Receipt, persistent store or diagnostic data. Invalidate on hide, blur after verification, navigation, cancel, expiry, disconnect or leaving verified idle. Handle native prompt focus separately and require visible foreground owner on return. Recheck before insertion. Use explicit Hide and maximum 15 seconds from display. Do not retain prior data for animations.
7. **Readiness.** Probe results identify scope and timestamp. Enabled, enrolled, preferred, usable and actually offered are separate. Unknown capability never becomes false detection. Device support differs from active effect. Preview draws a synthetic model locally, accepts no credentials, issues zero enforcement commands. Restore is clear only after authoritative readback. Expose nonsecret pending category and next action.

## Freeze evidence
Rust fixtures for every phase, missing and future values, invalid metadata, cross-epoch reordering, duplicate receipts, changed methods, configuration conflict, unavailable device and interrupted restoration must pass through the real serialized adapter with identical copy IDs and action eligibility. Add independent schema and behavior checks on both sides. Validate fixture imports absent from shipped bundle. SL-01 freezes status vocabulary, SL-02 drafts, SL-03/04 methods and operations, SL-05/08 restoration and evidence. Reopen affected gate on incompatible change. B views consume adapters only.

