# The account was limited or deleted

Telegram limits or bans accounts that it thinks send spam or abuse the API: too many messages to
strangers, many accounts from one place, bulk joins, automated actions that look like spam. The
decision is Telegram's, and pyrorust can't change it.

- A **limited** account can't write to people who don't have it in their contacts.
  [@SpamBot](https://t.me/SpamBot) tells whether an account is limited and until when.
- A **deleted** or **banned** account answers every request with errors such as
  `USER_DEACTIVATED` or `USER_DEACTIVATED_BAN`. Appeals go through
  <https://telegram.org/support>.

New accounts, and accounts that start using the API right after they are made, are watched more
closely. Read Telegram's [API terms](https://core.telegram.org/api/terms) before automating a user
account.
