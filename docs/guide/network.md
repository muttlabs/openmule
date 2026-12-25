# Networks, VPN and speed

openmule uses two networks at once: **eD2K**, with servers, and **Kad**, without them.

## Servers

openmule downloads a list of servers on the first start and connects to one. In **Network**
you can connect to another, or add one by its address or a whole list by its `server.met` URL.
Pasting an `ed2k://|server|…` link works too.

Be careful with lists from unknown sites: some servers spy or announce fakes.

## Kad

It connects by itself and needs nothing from you. If it can't find contacts, check the
*Kad bootstrap (nodes.dat) URL* under **Settings → Advanced**.

## Ports

TCP 4662 and UDP 4672 by default. You can change them under **Settings → Network and ports**, or ask for *New random ports at every start*, which needs a router that opens ports
by itself. A ↻ marks the settings that need a restart.

## Obfuscation

*Hide my traffic from simple filters* is on by default and works as in eMule and aMule. It
keeps some providers from slowing you down; it does not make you anonymous. *Only talk to clients that hide their traffic* refuses everyone else, so you get fewer sources.

## VPN

Write the VPN's IPv4 address in *Network address to use*. All eD2K and Kad traffic then goes
through it. If the VPN drops, openmule stops all of it instead of using your normal connection,
and resumes when the address is back.

## Proxy

*Proxy* accepts `socks5://` and `http://` addresses, with `user:password@` if needed. It covers TCP
only: Kad and other UDP traffic go direct. For privacy, use a VPN.

## IPv6

On by default, except with a proxy or a fixed network address. It helps most with a Low ID.

- openmule asks the router to open the ports for IPv6 too. If the router can't, allow them in its
  IPv6 firewall.
- Your IPv6 address is only given to others once it is known to work. You can change that in
  *Share my IPv6 address*.
- Servers and Kad themselves still use IPv4.

## Other computers at home

With *Find openmule on my local network* on in both, two computers download from each other at
full speed, without using your internet connection, your limits or the queue. The others see that
you run openmule, not what you share. It uses UDP port 5353.

## Speed

Under **Settings → Bandwidth** you can choose a preset or your own limits; `0` means none.
If browsing gets slow while openmule runs, limit the upload to about 80 % of what your connection
gives.

Save the limits as a profile, for example *Night*, and switch between profiles from the top bar.

At the bottom, **Schedule** switches profiles by itself: *Night* from 23:00 to 08:00, or *Work* on
weekdays. The rest of the time your usual limits apply, and a profile you pick from the top bar stays
until the schedule changes again.
