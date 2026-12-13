# Changelog

## 0.1.0 (unreleased)

First release. Same API and behavior as humantime 2.4.0 and humantime-serde
1.1.1 (verified by differential tests), except that formatting times before
1970 works and serializing times after 9999 returns an error instead of
panicking.
