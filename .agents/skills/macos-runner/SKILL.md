---
name: macos-runner
description: "Sets up, hardens, and operates self-hosted GitHub Actions runners on macOS. Use when registering an Apple silicon or Intel Mac, configuring launchd, isolating trusted jobs, routing with runner groups and labels, or diagnosing offline, queued, and Xcode environment failures. Don't use for GitHub-hosted runners, local act execution, or Apple signing and provisioning itself."
compatibility: "Live setup requires a supported macOS host, a dedicated non-admin runner account, GitHub runner administration permissions at the chosen scope, and outbound connectivity to GitHub. Jobs using Docker container actions, job containers, or service containers require Linux runners."
metadata:
  category: "build-delivery"
  source: "https://docs.github.com/en/actions/concepts/runners/self-hosted-runners#self-hosted-runner-security"
  sourceVersion: "actions/runner v2.338.2@d1eb12d4b115c301201de27d667284e1a80f2ab5; GitHub Docs and Apple Xcode requirements checked 2026-11-22"
  createdBy: "github-copilot/gpt-6.2-sol"
  createdAt: "2026-11-22T10:33:29+01:00"
  updatedBy: "github-copilot/gpt-6.2-sol"
  updatedAt: "2026-11-22T10:33:29+01:00"
---

# Self-hosted macOS runner

## 1. Decide who can run code on the Mac

1. Identify the target repository/organization, protected refs, allowed workflows, runner account, expected credentials, and whether it must recover before anyone logs in. Read [GitHub's self-hosted runner security guidance](https://docs.github.com/en/actions/reference/security/secure-use#hardening-for-self-hosted-runners).
2. Use a dedicated host and non-admin account with no personal files, SSH keys, signing keys, or broad `sudo` grants. Keep public repositories, forks, and other untrusted code off persistent runners. A private repository is not enough: anyone who can cause arbitrary code to run in an eligible job must be trusted with the host and its retained state. A job not receiving GitHub secrets can still reach what the runner account can access.
3. For one trusted private repository, consider repository scope. For a shared fleet, restrict an organization/enterprise [runner group](https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/manage-access) to selected trusted repositories and, where supported, selected workflows at protected refs. Do not fall back to a broadly available default group. Labels select capabilities, not access. For jobs outside the trust boundary, use GitHub-hosted runners or disposable isolated hosts. An ephemeral runner registration limits job count; it does not wipe the Mac.
4. Require direct approval for runner registration, group/permission changes, publishing or dispatching the smoke workflow, or permanent removal. Keep registration/removal tokens out of chat, command history, recordings, and logs. Do not disable TLS validation, Gatekeeper, or macOS privacy controls to make a runner work.

## 2. Install and register

Read [setup](references/setup.md) when installing or changing the account, architecture, registration scope, or service mode. Use the version and checksum for the chosen scope and architecture. Prove the listener reaches `Listening for Jobs` in the foreground under the runner account before installing the service. For unattended recovery, prove the required login/reboot behavior on the Mac; the bundled service is a per-user LaunchAgent, not a system LaunchDaemon.

## 3. Route a trusted smoke job

1. Check the runner's reported group, labels and Idle status under **Settings → Actions → Runners** at its registration scope. Check that the repository can see the runner or group.
2. Read [smoke.yml](assets/smoke.yml) and adapt it as a manual workflow on the default branch of the permitted private repository. For repository scope, replace the group mapping with `runs-on: [self-hosted, macOS, ARM64, trusted-macos-arm64]`. For Intel, use `X64` in the labels and checks, use the actual custom label, and expect `uname -m` to report `x86_64`. The example assumes Xcode is required; omit Xcode probes for non-Xcode hosts. Use a unique label if proving one Mac rather than a pool.
3. Dispatch only from the reviewed default branch after access restrictions are in place. Verify the job ran on the intended runner (job setup log), passed the architecture and intended Xcode/SDK checks, and returned the runner to Idle. A skipped job, a green `actionlint`, or a successful SSH probe is not runner verification.

## 4. Operate or diagnose

Read [operations](references/operations.md) for queued/offline runners, service-versus-shell failures, updates, maintenance, or retirement. For Apple signing/keychain provisioning itself use `remote-xcode-signing`; for **local** GitHub Actions emulation use `act`.
