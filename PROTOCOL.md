# The link between RPC Studio and Dot

Version 1. Studio tells Dot that a device is there, so he can light up and hop onto Studio's window. That is all it does.

- **Dot listens, Studio connects.** Each works without the other.
- **One way.** Studio writes, Dot never answers. Whatever a reader might receive one day must be ignored.
- **This computer and this person only.** No network port.
- **Nothing private.** The kind of device, there or gone, optionally how strong the signal is and where Studio's window is. No names, serial numbers, ports, paths or commands. Dot does not act on anything else.

The code of Dot's side is `desktop/desk/src/link.rs`. Where that and this page differ, this page is right.

## Where

| System | Place |
|---|---|
| Linux | Unix stream socket `$XDG_RUNTIME_DIR/phylax-dot.sock`. No `XDG_RUNTIME_DIR`: no link. |
| macOS | Unix stream socket `~/Library/Application Support/Phylax Dot/phylax-dot.sock` |
| Windows | Named pipe `\\.\pipe\phylax-dot-<SID>`, the user's SID as text, for example `\\.\pipe\phylax-dot-S-1-5-21-1004336348-1177238915-682003330-1001`. Byte mode. |

## Only the same person

- **Linux, macOS:** the folder is open to its owner only (0700), the socket file too (0600), and Dot asks the system who is on the other end (`SO_PEERCRED`, `getpeereid`) and hangs up on anybody else. Studio should check the same way.
- **Windows:** the pipe's access list holds the user's own SID and nobody else, connections from other computers are refused (`PIPE_REJECT_REMOTE_CLIENTS`), and the first instance is made with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so Dot does not start listening behind somebody who took the name first. The pipe is inbound: open it with `GENERIC_WRITE | FILE_READ_ATTRIBUTES`, not for reading, and with `SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS`. Studio can get the server's process with `GetNamedPipeServerProcessId` and compare its SID.

## Messages

One message is one line of ASCII, ended by `\n` (`\r\n` is fine). Words are separated by spaces:

    DOT/1 <word> [name=value ...]

| Word | Meaning |
|---|---|
| `connected` | This connection has a device. A second `connected` on the same connection **replaces** the first: no second hop. Use it when the kind is known later. |
| `update` | New values for the device that is there. Without one: ignored. |
| `gone` | The device of this connection is gone, whatever kind is given. |

| Value | Meaning |
|---|---|
| `kind=` | `d1`, `d2`, `rpcortex` (any other RPCortex board) or `other`. An unknown kind counts as `other`. |
| `signal=` | Whole number from 0 to 100. How brightly his tail shines. Leave it out when it is not known: full. |
| `window=` | `x,y,width,height` of Studio's outer frame, whole numbers. X11 and Windows: pixels of the screen. macOS: points. From the top left of the main screen, down is larger. Leave it out where the system does not say (Wayland) and while the window is minimized. |

A connection has at most one device. With two devices, open two connections. A `connected` starts with nothing: `signal` and `window` of an earlier one do not stay.

Order of the values does not matter. Unknown names are ignored, so a later Studio may add some. A value that does not fit is treated as missing; the rest of the line still counts. A line with an unknown word, another version or no sense at all is ignored, and the connection stays open.

**Versions.** `DOT/1` stays for everything that an older Dot may simply ignore. A change that must not be misread gets `DOT/2`, and Studio then sends both lines.

## Limits

- A line is at most 200 bytes without its end. A longer one ends the connection.
- 20 messages in a second for each connection; what comes on top is dropped. Keep to 10, and send the last state again if you had to hold some back. More than 1000 in one second ends the connection.
- 4 connections at a time. Further ones are closed at once.
- Numbers for the window: x and y between -99999 and 99999, width and height between 1 and 99999.
- Half a line at the end of a connection does not count.

## Coming and going

- **Hanging up means gone.** If Studio crashes, his light goes out by itself. So keep the connection open as long as the device is there.
- **Dot is not running:** connecting fails (no file, or refused; on Windows "file not found"). Try again every few seconds while a device is there, not more often. "Pipe busy" on Windows: try again shortly.
- **Dot starts later:** the next try succeeds. Send `connected` with the state as it is now. He charges up and goes to the window then.
- **Dot stops or restarts:** writing fails (broken pipe). Close, and go on trying as above.
- **Studio starts later:** nothing to do, Dot waits without using any time.
- **A connection that never says anything** is fine and shows nothing. This is how Studio may ask whether he is there.
- **Two devices, or two Studios:** he stays lit until the last one is gone. Signal and window are those of the last line that gave them.

If he cannot find Studio's window himself and no `window=` came, he charges up where he is. On KDE, X11, Windows and macOS he looks for it himself, by the program's id `app.novalabs.rpcstudio` (Linux), `rpc-studio.exe` (Windows) or "RPC Studio" (macOS), so `window=` is only a help.

## Examples

A whole visit:

    DOT/1 connected kind=other
    DOT/1 connected kind=d2 window=310,140,1200,820
    DOT/1 update window=420,180,1200,820
    DOT/1 update signal=64
    DOT/1 gone

| Line | What Dot does |
|---|---|
| `DOT/1 connected` | A device of kind `other` |
| `DOT/1 connected signal=80 kind=d1` | A D1, light at 80 |
| `DOT/1 connected kind=toaster color=red` | A device of kind `other`; `color` is ignored |
| `DOT/1 connected kind=d2 signal=300` | A D2; the signal does not count |
| `DOT/1 update window=10,20,0,800` | Nothing: no width |
| `DOT/1 update window=1,2,3` | Nothing: a number is missing |
| `DOT/1 gone kind=d1` | Gone, also when it was a D2 |
| `DOT/2 connected kind=d2` | Nothing: another version |
| `DOT/1 open file=/etc/passwd` | Nothing: no such word |
| `dot/1 connected`, `DOT/1connected`, an empty line | Nothing |
| `{"device":"d2"}` | Nothing |
| 201 bytes or more in one line | Hangs up |

## Trying it out

In `desktop/`:

    cargo run -p desk --example hear                      # listens like Dot and prints what it understood, and what not
    cargo run -p desk --example say -- 20 connected kind=d2   # talks like Studio, stays for 20 seconds

`hear` uses the same code as Dot and the same place, so stop Dot first.
