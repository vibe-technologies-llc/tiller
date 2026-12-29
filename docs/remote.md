# Reaching your printer from outside

A tunnel of Cloudflare's carries your printer to a name of your own, such as `https://printer.example.com`. Whoever opens
it meets Cloudflare's login page first, and only those you let in get any further. `tillerd` checks Cloudflare's signature
on every request to that name and refuses what lacks it. No port of your router is opened.

At home nothing changes: you open the printer by its own address, as before, and nothing goes through Cloudflare. That
also works while your internet is down.

You need:

- **A domain**, the only thing here that costs money: a yearly fee, to whoever you buy it from. Cloudflare sells them too.
- **A Cloudflare account**, on the free plans. "Zero Trust" is free for up to 50 people, but asks for a payment method when
  you sign up.
- **`cloudflared`**, Cloudflare's own program, on the printer's computer or another one at home.

Below, `printer.example.com` stands for your name, `workshop` for your team and `ada@example.com` for an address you let
in. Cloudflare moves its menus now and then; these are from December 2026.

## 1. Bring the domain to Cloudflare

Log in to <https://dash.cloudflare.com>. Under **Domains**, choose **Onboard a domain** and follow the steps; at the end you
enter two name servers at your registrar. A domain bought from Cloudflare is there already.

## 2. Say who may come in

Do this before the tunnel, or the name is open to everybody for a while.

1. Choose **Zero Trust**. The first time, it asks for a team name: `workshop` gives you `workshop.cloudflareaccess.com`.
2. If those you let in have no Cloudflare account, go to **Integrations > Identity providers**, choose **Add new identity
   provider** and then **One-time PIN**. Cloudflare then sends them a code by e-mail.
3. Under **Access controls > Applications**, choose **Create new application**, then **Self-hosted and private**, then
   **Add public hostname**, and enter `printer` and `example.com`.
4. Add a policy with the action **Allow** that includes **Emails** and lists every address you let in, such as
   `ada@example.com`. Whoever it lets in may do everything with the printer. Never use the action **Bypass**: it lets
   people past without a signature, and `tillerd` refuses them.
5. Leave **Session Duration** at 24 hours, or choose how long one login lasts.
6. Create it, open it again with **Edit**, and copy the **Application Audience (AUD) Tag** from **Additional settings**.
7. For the tiller app, which is no browser, go to **Advanced settings** there, turn on **Managed OAuth**, and in it **Allow
   loopback clients**. **Grant session duration** is how long the app stays signed in, two weeks for instance. The website
   works without this step.

## 3. Dig the tunnel

1. Under **Networking > Tunnels**, choose **Create a tunnel** and give it a name.
2. Choose the system of the computer `cloudflared` will run on, and run the command it shows there. The command holds a
   secret of the tunnel's: keep it to yourself. `tillerd` never needs it.
3. On the tunnel's **Routes** tab, choose **Add route**, then **Published application**. Enter `printer` and
   `example.com`, and as the service URL `http://localhost:7125`. If `cloudflared` runs on another computer or in a container
   of its own, write the address it reaches the printer's computer at instead of `localhost`.

The service has to be `http`. A route of the kind `tcp`, or one to your whole network, hides from `tillerd` that somebody
came from outside, and it would take them for somebody at home.

## 4. Tell tillerd

Add this to `/etc/tiller/tiller.toml` and restart `tillerd` once no print is on:

```toml
[cloudflare]
team = "workshop"
audience = "the AUD tag you copied"
host = "printer.example.com"
```

Nothing else has to be set, `allowed_hosts` neither.

## 5. Try it

1. Turn off the Wi-Fi on your phone and open `https://printer.example.com`. Cloudflare's login page comes first, then the
   printer.
2. Log in with an address that is not on your list. Cloudflare does not let you through.
3. At home, open the printer by its own address. It asks for nothing.
4. In the tiller app, connect to the printer at home. It offers the address outside by itself: choose **Use it too**. Away
   from home, choose **Sign in to Cloudflare**, and your browser opens the login page.

The app takes the way home whenever the printer answers there, the tunnel when it does not, and says which beside the
printer's name. This is the desktop app and the Android app; the iOS app does not go away from home yet. Without having been at home first, enter `https://printer.example.com` as the printer's address.

If `tillerd` refuses you after the login, it says why, and its log says the same:

| It says | Do this |
|---|---|
| signed for another application than `audience` | Copy the AUD tag again |
| signed for another team than `team` | Compare `team` with **Zero Trust > Settings** |
| said nothing of this request | The application does not cover this name, or its policy is **Bypass** |
| the keys could not be fetched | The printer's computer has no internet, or cannot look up names |
| is this printer's clock right? | Set the clock of the printer's computer |

If the app or a window that is open does not get as far as that:

| It says | Do this |
|---|---|
| Cloudflare offers this app no sign-in, or does not take it | Step 7 of part 2 is missing |
| this account is not on the list | The policy does not list the address you logged in with |
| the tunnel to the printer is down | Start `cloudflared`, and see whether the printer has internet |
| the printer's server behind it does not answer | `tillerd` is not running, or the route's service URL is wrong |
| there is no internet here, or the name is wrong | Look at the connection of the device in your hand |
| a certificate has expired or is not valid yet | Set the clock of the device in your hand |

## If the app says this does not look like your printer

The desktop and phone apps remember a signing key the first time `tillerd` lets them in. They check it
before sending your API key or login again, even if the printer has moved. A change of network card or name
alone does not change this key.

If you reinstalled `tillerd`, lost its store or went back to Moonraker, check the address on the printer's
computer before choosing **It is the same printer**. A backup leaves the signing key behind. If you did
none of these things, leave the warning alone and check which device now has that address.

Use a network you trust for the first meeting and for plain HTTP. Someone in between can still pass the
question on to the printer and read what follows. A stock Moonraker is recognised by its network cards
and name, which another device can copy.

## On your phone

The website can sit on the home screen and open like an app, without the browser's bar. On an iPhone, open the printer in
Safari, press **Share** and then **Add to Home Screen**. On Android, open it in Chrome, press the menu and then **Add to Home
screen**, or **Install app**; by the printer's `http://` address at home Chrome may only make a shortcut that keeps its bar,
while the `https://` name of your tunnel installs it.

## Good to know

- **Cloudflare can read what passes**: what you see, what you send, and the G-code you upload. It is encrypted on its way to
  them and from them to you, not in between. If you would rather not have that, a VPN such as WireGuard or Tailscale brings
  you home without it.
- **A login ends** when its session does, also in a window left open. The page then loads itself again, once, which brings
  the login page or lets you straight back in. A print goes on regardless.
- **The app signs in for itself**, apart from the browser. What it gets from Cloudflare lies in your system's keyring or the
  phone's secure storage, is renewed without a question for as long as the grant lasts, and is never sent to the address at
  home. **Sign out of Cloudflare**, in the desktop app's printer menu, makes the app forget it; on Android, changing the
  address from outside or removing the printer does. Only revoking, below, ends it at Cloudflare.
- **A page cannot change over by itself.** At home, open the printer's own address: the word **Away** beside its name has a
  link to it.
- **To shut somebody out**, take their address off the policy and choose **Revoke existing tokens** in the application.
  A window they still have open stays until its session ends, or until you restart `tillerd`.
- **To log out**, open `https://printer.example.com/cdn-cgi/access/logout`.
- **Uploads end at 100 MB** on Cloudflare's free plan. Send larger files at home.
- **Slicers and KlipperScreen** cannot show Cloudflare's login page. Give them the printer's address at home.
- **Cameras** set up with an address of your home network show no picture outside.
- **What tillerd keeps**: the address somebody logged in with stands in the print history beside each print they started, in
  the store on the printer's computer, until you delete the job. Everybody who may use the printer sees it there. Backups
  of the store hold it as well, and no log does.

## Users and the API key

Once you have signed in as a local user, open **Settings** to see who can sign in. Add a user with the same password twice, change your own password with the old one, or remove another user. Removing a user ends its sessions. The person who adds a user remains signed in.

The API key is for programs such as slicers. Show it only when you need to copy it, then leave Settings to hide it again. Renewing it stops every program using the old key, including this app when it signed in with that key. The app saves the replacement for you. A local user can change the key. A Cloudflare sign-in, a trusted network and an API key do not have a local password to change.

Use HTTPS when the printer is reached beyond the same computer. On plain HTTP, passwords and API keys travel openly.
