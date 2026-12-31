This is a trial version of Kexat, for trying it out with made-up passwords only. Do not save a real one. These protections are missing:

- Every program that runs in your macOS account can read all saved values. Kexat asks for no Touch ID and does not tell apps or AI agents apart.
- The key lies in a file beside the vault. Whoever gets both files, from a Mac without FileVault or from a Time Machine backup, can open the vault.
- Kexat does not check whether FileVault is on or automatic login is off.
- There is no recovery key and no backup. If the key file is lost or damaged, everything saved is lost.
- There is no log, and Kexat does not notice when somebody puts an older or a changed vault in place.
- Nothing limits how much a program saves, changes or deletes.
- The installer checks that the download is complete, not who made it.
- Version 0.1 and later do not open this vault.

It needs a Mac with an Apple chip and macOS 15 or later. This line in Terminal installs it, and the same line updates it:

    curl -fsSL https://raw.githubusercontent.com/quiet-node/kexat/main/install.sh | sh

Then:

    ~/kexat-app/kexat setup
    ~/kexat-app/kexat add my-login --username me
    ~/kexat-app/kexat list
    ~/kexat-app/kexat get my-login
    ~/kexat-app/kexat stop

To remove Kexat, run `~/kexat-app/kexat stop` and delete the folders `kexat-app` and `kexat-demo` in your home folder. That deletes the saved logins too.
