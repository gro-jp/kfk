- **The installer keeps the settings file in your config directory**, `~/.config/kfk/settings.json`
  (`$XDG_CONFIG_HOME/kfk/settings.json` where that is set), beside the record of where the data home is, and
  leaves a link to it in the data home. Every kfk goes on reading `settings.json` of its data home and finds the
  file through that link, a kfk that is running too, so nothing is started again for it; `kfk config` and an
  editor change the file where it now is. An upgrade moves the file of an install that is there: it is written
  at the new place first, and the link then takes the old file's place in one step. A file that is in the config
  directory already is never written over: a data home that has set nothing takes it as its settings, and one
  whose settings differ keeps its own file, which the installer says.
- **`kfk config --move-to <file>`** (`-m`) does the same for any file, one among your dotfiles for example. With
  the data home's own `settings.json` for the file, the settings come back there. `kfk config` now says where the
  file is, and through which link.
- A data home that the installer did not make (one that `KFK_HOME` alone names, a throwaway one) keeps its file
  in itself and reads no other, as before.
