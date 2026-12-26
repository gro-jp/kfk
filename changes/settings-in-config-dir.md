- **The installer keeps the settings file in your config directory**, `~/.config/kfk/settings.json`
  (`$XDG_CONFIG_HOME/kfk/settings.json` where that is set), beside the record of where the data home is, and
  leaves a link to it in the data home. Every kfk goes on reading `settings.json` of its data home and finds the
  file through that link, a kfk that is running too, so nothing is started again for it; `kfk config` and an
  editor change the file where it now is. An upgrade moves the file of an install that is there: it is written
  at the new place first, and the link then takes the old file's place in one step.
  - A file that is in the config directory already is not written over. A first install takes it as its
    settings: no data home on record, and a data home that no kfk has used. Everywhere else the installer leaves
    a file that this data home does not go by, at every run, and says so: a second data home does not take the
    first one's file, nor does one that is installed for again after it was removed, and a file that you brought
    back into the data home, or left behind when you started from the defaults, stays as it is.
  - A link is left as it is: one in the data home that leads to another file, and one in the config directory
    that leads to the data home's own file.
  - An `XDG_CONFIG_HOME` that is no full path is refused by the installer: the file would go under the checkout.
- **`kfk config --move-to <file>`** (`-m`) does the same for any file, one among your dotfiles for example. With
  the data home's own `settings.json` for the file, the settings come back there. Where a link in the data home
  already leads to another file, nothing is moved, and kfk says so with exit status 1: bring the file home
  first. A directory is refused, and so are a link that leads nowhere and a file that leads back to the data
  home's own, which would become a link to itself. `kfk config` now says where the file is, and through which link.
- A data home that the installer did not make (one that `KFK_HOME` alone names, a throwaway one) keeps its file
  in itself and reads no other, as before. A copy of an installed data home holds the link, so it goes by the
  original's file until it is given its own: `KFK_HOME=<copy> kfk config --move-to <copy>/settings.json`.
