# Security

tfblink reads code that may come from strangers, for example out of a pull request. Reading must stay everything that happens.

- **The command** opens no connection and starts no other program. It changes a file only with `patch --write`. Text out of your code is cleaned before it is printed, so it cannot steer a terminal, a build log or a comment.
- **The page** reads your folder in the browser. Its first rule (Content-Security-Policy) allows connections to two addresses of GitHub only, and these are asked only when you paste a link.
- **The action** needs `contents: read`. It loads the program of the same release, compares its checksum before it starts it, and never writes into your project. A comment is written only when you switch it on.

Did you find a way around one of these? Please report it privately: on the page of this project on GitHub choose **Security**, then **Report a vulnerability**. A small invented example helps most. Please send no real code of your company.
