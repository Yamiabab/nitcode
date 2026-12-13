# Nitcode

Nitcode is a desktop code editor for Windows. It helps you create a project, sets up what the project needs, and opens it in a VS Code based editor.

## Requirements

- Windows 10 or 11 (64-bit)
- An internet connection the first time a project installs its dependencies

## Install

1. Run `Nitcode-Setup-0.1.0.exe`.
2. Follow the wizard and choose a folder.
3. Start Nitcode from the Start Menu or the desktop shortcut.

## Create a project

1. Click `New Projects...` on the home screen.
2. Enter a project name and pick a project type, for example Python or Electron.
3. Optionally choose a folder. A folder with the project name is created inside it.
4. Click `Create`. Nitcode creates the files, installs what the type needs and shows progress.
5. When setup finishes, the editor opens with your project.

If setup fails, the project is not added to the list. Open `View log` on the setup screen to see what happened.

## Work with projects

- The home screen lists your projects. Click one to open it.
- The trash button asks you to choose:
  - `Remove` takes the project out of the list and keeps the folder.
  - `Delete` removes the folder too.
- `Import .nc...` adds an existing project from its `.nc` file.

## Edit and run

- The editor is based on VS Code, with the same shortcuts, panels and extensions support.
- The play button next to the project name runs the project.
- The small arrow next to it opens a menu:
  - `Run Project` runs the project commands.
  - `Fix Project` re-runs the setup commands, useful when dependencies are missing.

## Project types

Project types are read from the `.pconfig` folder next to the app. You can add or edit type files there and restart Nitcode to see them in the list.

## Project files

Each project contains a `<project name>.nc` file. It marks the folder as a Nitcode project and stores its type and settings. It is a binary file, so leave it as it is.

## Extensions

Open `Extensions...` on the home screen to see installed extensions and install more from a local `.vsix` file. Online marketplace downloads are disabled.

## Your data

Settings, the project list and the editor profile are stored in `%APPDATA%\Nitcode`.

## Uninstall

Open Windows Settings, go to Apps, find Nitcode and choose Uninstall. Your project folders are not deleted.
