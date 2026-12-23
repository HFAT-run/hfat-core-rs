# Security policy

`hfat-core` is the base of the hfat exchange clients, and a venue client such as `hfat-gate` is written on it. They sign requests with an exchange API key and send them over the network, so a defect in them can cost a user money. Please report such a defect privately.

## How to report

Use the private vulnerability reporting of this repository on GitHub. Open the Security tab and choose "Report a vulnerability".

Do not open a public issue or a pull request for a vulnerability. Do not paste an API key, a secret, a signature or a request that a real account made. Replace each of them with a placeholder.

A report is most useful with these facts:

- The crate, its version and the feature set you built.
- What an attacker can do, and what they need first.
- The steps to reproduce it, as a short program or as a recorded request with the key replaced.

## What is in scope

A defect in the crate of this repository that does one of these:

- It exposes an API key, a secret or a signature, in a log line, an error text, a `Debug` output or a request.
- It signs a request wrongly, or sends a signed request to a host that the caller did not choose.
- It weakens the protection of the connection, for example the check of the server certificate.
- It makes a vulnerability of a dependency reachable through the use of the crates.

## What is not in scope

- A defect in the exchange service itself. Report it to the exchange.
- A loss from a trading decision of a program that uses these crates. The crates are an unofficial client and give no financial advice.
- A key that its owner published or gave away.

## Supported versions

Only the newest release of the crate receives security fixes. Before the first release, only the `main` branch does.

## After you report

The maintainers confirm that they received the report and investigate it. They publish the fix together with a GitHub security advisory, and they credit the reporter in it unless the reporter asks them not to.
