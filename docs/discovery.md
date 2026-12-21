# LAN discovery (mDNS)

## Connect from the native app

The native app browses continuously, independently of the selected backend or
whether the discovery panel is open, and deduplicates installations by UUID.
Select **Connect** explicitly to use a discovered server. Before opening its
WebSocket, the client checks `/api/info` for the expected service, supported API
major, `instance.identity` capability, and a UUID matching the discovery record.
mDNS and this identity check are not authentication or proof of trust. Manual
URLs remain supported, including older API-v1 servers without installation
identity; applying a manual URL clears the discovered identity binding.

**mDNS is unauthenticated discovery.** Anyone on the local multicast domain can
advertise records. TXT `id` and `api` are hints; `/api/info` remains authoritative.
The instance UUID is identity, not authentication, and matching it does not
prevent malicious impersonation. No physical state or secrets are advertised.

URL edits are drafts until **Apply**. The applied URL and selected discovered
UUID are persisted, not unapplied drafts or discovery results. Switching to
**Local USB** retains the last remote target; switching back uses that applied
URL and UUID. Discovery updates never automatically switch servers or migrate a
saved URL, even if the same UUID appears at a new address. Browsers and PWAs do
not browse mDNS; open the server URL directly.

## Server advertisements

The server advertises DNS-SD service type `_ebc-battery._tcp.local.` with exactly
two TXT keys: `id=<persistent installation UUID>` and `api=1` (the machine API
major). Its default instance name is `EBC Battery Tester <first8 UUID>` and its
hostname is `ebc-<fullUUID>.local.`. DNS name conflict resolution does not change
the UUID. The advertised port is the actual bound HTTP port, including when
configured with port zero, not a container's externally mapped port.

`EBC_MDNS=true` is the default; `EBC_MDNS=false` disables advertisement. Wildcard
HTTP binds automatically advertise non-loopback interface addresses of the bound
family (IPv4 for `0.0.0.0`, IPv6 for `::`); concrete binds advertise that address.
Loopback-only binds skip advertisement. Advertisement failures are logged and
nonfatal: HTTP and device operation remain available.
IPv4-mapped IPv6 binds are conservatively not advertised; use an ordinary IPv4
or IPv6 bind instead. Concrete scoped IPv6 publication stays on its bound interface.

## Address selection and network troubleshooting

Resolved IPv4 and unscoped IPv6 addresses (including ULA IPv6) produce numeric
HTTP URLs, with IPv6 addresses in brackets. Scoped IPv6 link-local results are
retained in discovery but are not connectable because the current URL stack
cannot represent their scope; use a reachable IPv4 or unscoped IPv6 address.

mDNS is link-local multicast and needs a network topology that passes multicast.
Container bridge/NAT networks may hide advertisements, expose container-only
addresses, or publish a different host port than the bound HTTP port.
Use host/LAN networking or a suitable mDNS reflector.
Mapped HTTP ports alone do not guarantee discovery or that an advertised endpoint
is reachable. Manual URLs remain the fallback across routed networks, reverse
proxies, and multicast restrictions.

See [server configuration](configuration.md) and [machine API discovery](api.md).
