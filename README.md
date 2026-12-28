# <img src="sign/sign.svg" width="34" align="top" alt=""> tfblink

**Which lines of your Terraform break when you update the AWS provider?** See them before you update, with what to write instead. For OpenTofu too. [اقرأ بالعربية](README.ar.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="github/result-en-dark.png">
  <img src="github/result-en-light.png" alt="An invented project on its way from version 5.100.0 to 6.75.0. Each line is a file. Four places break: vpc is now domain in network/nat.tf, log_group_name is gone in network/logs.tf, and two in tiles/server.tf.">
</picture>

Each line is one file on its way to the new version. A line that hangs down breaks. In your project:

```
tfblink upgrade 6
```

Or [open the page](https://mabdelbaky1-lab.github.io/tfblink/) and drop your folder, or paste a piece of code or an error message. It is read in your browser, nothing is uploaded. For a public project the address can carry the question: `mabdelbaky1-lab.github.io/tfblink/?project=github.com/OWNER/PROJECT`. A link to a folder or a pull request works too.

**What it cannot know:** it compares names, not meanings. New defaults and rules for values are in no list; what the official guides say about them stands under "Look here yourself". It covers the AWS provider only. It does not replace `terraform validate` or `tofu validate`: it answers before you have downloaded anything, and it always says how much it did not check.

**Does it agree with the official check?** On 28 December 2026 it named 134 places in 84 old public projects *before* their update to 6.75.0. *After* the update `tofu validate` refused the same 134 places, and nothing else that was new in their own code. [How this was done, and what it does not show](#compared-with-the-official-check).

## In 20 seconds

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="github/terminal.png">
  <img src="film/film-en.gif" alt="A folder is dropped on the page. Eighteen lines run across, three of them hang down. Below stands what to write instead. The patch is applied, and in the terminal one place is left for a person.">
</picture>

## Check every pull request

Renovate and Dependabot open a pull request for the new version. This says in it what the new version breaks:

```yaml
# .github/workflows/tfblink.yml
name: tfblink
on: pull_request
permissions:
  contents: read
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: Mabdelbaky1-lab/tfblink@v0
        with:
          to: "6"          # leave it out to check only the version in use
```

- Marks stand beside the lines (GitHub shows ten errors and ten warnings of one step), the whole report in the summary of the run. Only what breaks makes the run red.
- The version of today comes from the branch that the pull request goes into, because the robot has already changed it in its own.
- It can read, nothing else. With `comment: true` and `pull-requests: write` it also keeps one comment in the pull request up to date.
- More: `folders`, `strict`. All of them stand in [action.yml](action.yml).

## Get the command

One file with all lists inside. It never opens a connection.

| | |
|---|---|
| **Linux** | [x64](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-x86_64-unknown-linux-musl.tar.gz), [Arm](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-aarch64-unknown-linux-musl.tar.gz) |
| **macOS** | [Apple chip](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-aarch64-apple-darwin.tar.gz), [Intel](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-x86_64-apple-darwin.tar.gz) |
| **Windows** | [x64](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-x86_64-pc-windows-msvc.zip), [Arm](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-aarch64-pc-windows-msvc.zip) |
| **With Rust** | `cargo install --git https://github.com/Mabdelbaky1-lab/tfblink tfblink` |
| **No internet** | [the page as one file](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-offline.html), it opens with a double click |

The programs are not signed by Apple or Microsoft, so both warn when you open one. To be sure where a file comes from: `gh attestation verify FILE --repo Mabdelbaky1-lab/tfblink`.

## What you can ask

| | |
|---|---|
| `tfblink upgrade 6` | what breaks, what is old, what to look at. Any two versions, also small steps: `upgrade 6.75.0 --from 6.20.0` |
| `tfblink patch 6` | writes the changes that already work with your version of today. `--with-update` adds those that need the new one, and the version rule. It shows them; `--write` changes the files |
| `tfblink check` | wrong names in the version you use now, with "did you mean" |
| `tfblink range` | how far you can go without a change |
| `tfblink history aws_instance` | the life of one resource |

![tfblink upgrade 6 on the same project in the terminal: the places that break, and in the last lines the answer and the command that repairs them](github/terminal.png)

- **Exit codes:** 0 nothing breaks, 1 something breaks, 2 it could not be done, 3 only with `--strict`: not everything could be checked.
- **For other programs:** `--format json`, `github`, `markdown` or `sarif`.
- **In front of an AI agent:** `tfblink check --strict --format json` tells it which names it invented.

## Compared with the official check

28 December 2026, on GitHub's computers, with OpenTofu 1.13.13, version 6.75.0 of the provider and the lists of 193 versions:

| | |
|---|---|
| **Before and after an update** | 84 public projects whose own rule allows only version 5. tfblink read them as they are and named 134 places. Then the rule was changed to 6.75.0 and `tofu validate` was asked: the same 134 places. 95 stood in its first answer, 13 came up when its first errors were taken out, 26 when errors from before the update were taken out too |
| **Code that is right** | 21 places in well-known public modules and 67 small pieces of odd but right code: tfblink called nothing broken that the official check accepts |
| **300 planted mistakes** | none missed. 289 seen by both, 7 by the official check only when it was asked in a second way, 3 are only "look here" in tfblink, 1 could not be compared. In a larger set of 3,504, which was not put to the official check, 98.2 % were named |
| **Time, the middle project** | tfblink 0.01 seconds. `tofu validate` 2.4 seconds, and before it `tofu init` with a download of 174 MB: 5.2 seconds (measured in three projects) |

What this does not show:

- The projects were found by a text search for names that the official guide calls gone. So it says little about rare names. Most of the projects are small.
- 12 more projects could not be compared, because OpenTofu could not prepare them. Most of them hold code that no version accepts.
- In one project six more places stood inside modules of others. These are only there after `init`; without them tfblink says "not checked".
- What was wrong before the update already is not counted here. And nothing here is about values, new defaults or what `plan` says.

The scripts and the list of the projects are in [proof/validate](proof/validate), so anybody can repeat it.

## What the groups mean

| | |
|---|---|
| **Breaks** | the new version stops with an error here |
| **Version rule** | the rule in your code does not allow the new version |
| **Old** | still works, but the provider calls it deprecated |
| **Look here yourself** | the meaning changed, not the name. No list can decide this |
| **Not checked** | what was left out, and why: modules from other places, other providers, names behind values that nobody can know from the code |

A wrong "Breaks" is the worst fault this tool can have. If you see one, [please tell us](https://github.com/Mabdelbaky1-lab/tfblink/issues/new/choose).

## Build it

Rust and Node, nothing else, and no foreign packages.

```
rustup target add wasm32-unknown-unknown      # once, for the page
./build.sh                                    # dist/: the command and the page
./check.sh                                    # all checks; needs Python and Chrome too
```

How the engine works: [core/ENGINE.md](core/ENGINE.md).

## Where the lists come from

From [terraform-aws-schema](https://github.com/lonegunmanb/terraform-aws-schema) (MIT), made out of the [AWS provider](https://github.com/hashicorp/terraform-provider-aws) (MPL-2.0). The hints come from the upgrade guides of the provider.

MIT licence. Not made or approved by HashiCorp, OpenTofu or Amazon. AI tools helped in the process.
