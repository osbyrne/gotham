# Gotham Google OAuth review draft

Project [gotham-518514](https://console.cloud.google.com/auth/verification?project=gotham-518514) uses a desktop client. This is a working draft for review before publication.

## Proposed homepage copy

Gotham is a desktop workspace for organizing messages, meetings, contacts and tasks. Connect a Google account, then select Sync now to bring recent activity into a searchable local timeline. Open a person’s record to see related activity. Google access is read-only. You can disconnect from the Connectors page.

Link the published privacy policy directly from this page and provide a working way for reviewers to access the desktop app.

## Permission explanations

| Permission | What to demonstrate |
| --- | --- |
| openid, userinfo.email, userinfo.profile | Gotham identifies the connected account by ID and shows its email address, falling back to its name. Check whether the name fallback justifies profile access. |
| gmail.readonly | Sync lists up to 25 recent messages and requests metadata. The timeline displays the subject, sender, recipients and snippet when returned. Confirm whether Gmail metadata access suffices before requesting broader access. |
| calendar.readonly | Sync reads up to 50 events from the primary calendar and relates attendees to events. Test calendar.events.readonly and narrow the declaration and client together if sufficient. |
| contacts.readonly | Sync requests names, email addresses, organizations and phone numbers for up to 100 connections. Show how people and organizations appear in the workspace. Remove unused fields before review. |
| tasks.readonly | Sync lists task lists and reads tasks for the timeline. Show the imported task and its source. |

## Privacy disclosures to verify before publication

Gotham exchanges the authorization code with Google using a local callback. The desktop app stores credentials, account identifiers and tokens in its local SQLite database. Imported records persist separately. Disconnect clears local tokens and account metadata. It leaves previously imported activity, entities and client credentials in place. Users can also remove access from [Google Account connections](https://myaccount.google.com/connections).

Document a tested deletion procedure for imported and derived records, retention periods, backup behavior and the support contact. Trace access through the local server, mobile endpoints, exports and any AI features before making claims about sharing or device-only processing. Confirm compliance with Google’s Limited Use requirements and disclose the actual practices in the public policy.

## Recording and submission

1. Use a separate consenting test account with synthetic messages, events, contacts and tasks. Keep the protected account enrolled in Advanced Protection.
2. Record the English consent flow from Connect Google through the local callback. Show the project client ID and permissions. Keep secrets, authorization codes and tokens out of the recording.
3. Run Sync now and demonstrate each permission above using the imported records. Show disconnect and how to delete data.
4. Verify the homepage domain in Search Console. Add the public homepage, linked privacy policy and authorized domain in Branding. Confirm the production audience before publishing.
5. Supply the demo video, permission justifications and reviewer access instructions in the Verification Center. Document whether restricted data passes through a server for Google’s assessment decision.

[Verification requirements](https://support.google.com/cloud/answer/13464321) · [Restricted scope review](https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification)
