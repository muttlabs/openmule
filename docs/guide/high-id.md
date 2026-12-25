# Getting a High ID

Other users can only connect to you when your ports are open. On eD2K that is called a **High
ID**; on Kad, being **open** instead of firewalled. With a Low ID you can still download, but from
fewer sources and more slowly.

The bar at the bottom and the **Network** page show which one you have.

## What to do

1. **Let openmule open the ports.** *Open ports on the router automatically* is on by default,
   under **Settings → Network and ports**. Most home routers support it (UPnP, PCP or
   NAT-PMP), but in some you have to turn UPnP on.
2. **Or open them yourself.** In your router's port forwarding, send **TCP 4662** and **UDP 4672**
   to the computer that runs openmule. **Network** shows the ports in use, in case you changed
   them.
3. **Allow openmule in the firewall** of the computer.
4. **Reconnect** to the server: it decides your ID when you connect.

With Docker, see the notes on [its page](docker.md).

The **Network** page checks your connection and says what to do; **Test again** repeats the tests.
No outside service is needed: the server and other Kad users try to reach your ports.

## When it is not possible

Some providers put many customers behind one address (CGNAT), and then no router setting helps.
You can ask your provider for a public IPv4 address, or use a VPN that forwards ports. Apart from
that:

- **IPv6** often works when IPv4 doesn't. It is on by default; see
  [Networks, VPN and speed](network.md).
- **Connect Low IDs to each other** lets two users with a Low ID reach each other with the help
  of a server or of Kad. It needs Kad on, works through most home routers, and is compatible with
  recent versions of other clients.
