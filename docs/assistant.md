# An assistant at your printer

An AI assistant that already runs on your computer, such as Claude Code, Claude Desktop, Codex or one inside an editor, can
use the tiller desktop app. You can ask it why a print stopped, whether a file suits your printer, or what an error of
Klipper's means, and it looks for itself instead of asking you to copy things over.

tiller has no assistant of its own and sends nothing to anybody by itself. It answers the one you connect, over a protocol
called MCP, on this computer only.

## Switch it on

It is off until you switch it on.

1. Open tiller's **Settings** and turn on **Let an assistant in**.
2. Under **Connect an assistant**, copy the lines for yours. They name the program to start, with the word `mcp` behind it.
3. Restart the assistant if it was open. While it is connected, tiller's header shows **Assistant**.

tiller has to be open: the assistant sees what tiller sees, through its connection and its login. It can look at every printer
you allow it, not only the one open in the window, and each answer says which printer it is about. If two of your printers have
the same name, tiller numbers them for the assistant: “Ender (1)” and “Ender (2)”.

## What it may do

For each printer you choose one of these:

| | |
|---|---|
| **Nothing** | The assistant is not told that the printer exists |
| **Reading** | It may read, and stop the printer in danger. Where every printer starts |
| **Asking** | It may also propose something, and you are asked each time |

**Reading** covers the printer's state and errors, temperatures, the console, the print history, the bed mesh, macros, G-code
and configuration files, and what tiller's check found in a G-code file, line by line. Only `tillerd` checks files, so with a
stock Moonraker the assistant is told that there is no check.

With **Asking** it can propose to pause, resume, cancel or start a print, to set a temperature, to home and to run a macro.
Each time, a question appears at the bottom of tiller's window, whichever printer is open there. It begins with the name of the
printer it is about, and says which assistant asks and what would be sent. Allowing it does not switch to that printer. Nothing is sent until you press **Allow**. If you press **No**, do nothing for 45 seconds, lose
the connection, or the print changes meanwhile, it is not done, and it is not done later either. After two questions refused
or left alone, it can ask no more until you press **Let it ask again** in the settings.

With the window closed nobody can be asked, so the assistant is refused, and a question that was open is withdrawn. If
notifications are on, one tells you. Pressing it opens the window; the assistant then has to ask again.

**G-code as text** is a switch of its own, off at first. With it the assistant may also propose lines of G-code while nothing
prints, and write new files. You see the whole text first, so read it: nobody else checks whether it is sensible.

**The emergency stop** is the one thing it can do without asking, wherever it may read. It is told to use it only in danger or
when you say so. With several printers it has to say which one: tiller never guesses. A stop that was not needed costs you the print.

What tiller never does for an assistant: logins, users and keys, updates, restarting or switching anything off, power switches,
`SAVE_CONFIG`, raising a limit, replacing or deleting a file, and changing these settings. A macro that contains one of those
commands is refused too, even if you would allow it. Run it yourself.

## Ending it

Press **Assistant** in tiller's header. That closes the connection and switches the setting off, and an open question
is withdrawn. **What was asked** in the settings lists what each assistant wanted and what came of it, until you close tiller.

## What you should know

- **What the assistant reads leaves your computer**, unless its model runs there. File names, console lines and pieces of your
  configuration go to the company behind it. tiller leaves out its own keys, whatever is called a password, token, secret or key in a
  file, and the login in an address. It cannot recognise a secret that is called something else.
- **tiller guards what goes through tiller.** An assistant that may run programs, use the mouse or open web pages on your computer can
  reach the printer in other ways, just as you can, and could press **Allow** itself. Do not let it use the mouse and the keyboard
  while it may ask here, and look at what it wants to run in a terminal.
- **A file can try to give orders.** Text in a G-code file from the internet may be written to steer an assistant. tiller marks it
  as data, but an assistant can still fall for it. That is why everything is asked, and why you should read the question,
  not the assistant's summary of it.
- **It can be wrong**, and it cannot see your bed. Whether that is clear and which filament is loaded only you can tell.

## If it does not work

| The assistant says | Do this |
|---|---|
| The tiller app is not running | Open tiller, as the same user |
| Assistants are switched off | Turn on **Let an assistant in** |
| Only reading is allowed | Choose **Asking** for that printer, if you want that |
| No printer that it may see is open | Tell it which printer you mean, or choose one at the top left of tiller |
| The printer wants signing in | Open that printer in tiller once |
| Several printers have this name | Give them different names, or tell it which number you mean |
| The window is closed | Open tiller's window, and let it ask again |
| It has no tools of tiller's | Look whether the path in its settings still leads to tiller, and restart it |
