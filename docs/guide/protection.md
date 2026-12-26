# Protection

## Leechers

Leechers take without giving back, or cheat to skip the queue. With *Protect me from leechers*
on (the default), openmule:

- bans for two hours those who keep changing their identity
- moves to the end of the queue those who ask again and again, and bans them if they go on

You can add your own rules under **Settings → Protection**. Each looks for a text in the
name or in the client software, and then bans the client, never uploads to it, or uploads to it
last. Computers on your local network are never punished.

## Unwanted messages

*Filter spam messages* drops messages that contain web links and come from strangers, or that
arrive in floods. *Messages from friends only* drops all the others.

## Blocking addresses

openmule reads an IP filter from `ipfilter.dat` in the [data folder](updates.md) when it starts,
in the same format as eMule. IPv6 lines work too:

```
001.002.003.000 - 001.002.003.255 , 000 , description
2001:db8::/32 , 000 , description
```

## Dangerous files

- [Likely fakes](searching.md) are hidden in search results.
- openmule asks before opening a program that you downloaded.
- *Ask before downloading a file again* warns you about files that you finished or cancelled
  before.

## What others can see

These networks are public. Others see your IP address, your name on the network and the files you
share. Obfuscation only hides the traffic from simple filters. If you use a VPN, see
[how to tie openmule to it](network.md).
