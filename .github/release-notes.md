This is a first trial version of Kexat, for made-up passwords only. Some protections are still missing.

It needs a Mac with an Apple chip and macOS 15 or later. This line in Terminal installs it, and the same line updates it:

    curl -fsSL https://raw.githubusercontent.com/quiet-node/kexat/main/install.sh | sh

Then:

    ~/kexat-app/kexat setup
    ~/kexat-app/kexat add my-login --username me
    ~/kexat-app/kexat list
    ~/kexat-app/kexat get my-login
    ~/kexat-app/kexat stop

A later version may not be able to open the vault of this one.

To remove Kexat, run `~/kexat-app/kexat stop` and delete the folders `kexat-app` and `kexat-demo` in your home folder. That deletes the saved logins too.
