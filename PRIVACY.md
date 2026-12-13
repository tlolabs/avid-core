# Privacy

AVID Core processes selected artwork, audio, video and transcripts locally.
Production builds link the media libraries directly. The linked FFmpeg build
enables only local file access and disables networking. The optional
`legacy-subprocess` reference feature is excluded from shipping builds.
Core has no analytics, tracking, crash reporting, application update client or
persistent log store. Progress and errors returned to the host can contain
local paths. The host controls file permissions, diagnostic retention and any
sharing of output.

## Optional model downloads

The Swift transcription package can import models from a local directory or
download a selected model over HTTPS from Hugging Face and its delivery
providers. A download discloses the network address and the requested public
repository, revision and files to those services. The store verifies file sizes
and SHA-256 digests and retains partial downloads for resumption. It does not
send recordings or transcripts to obtain a model. Recognition uses installed
files. Hosts can supply a local directory or request offline use.

On iOS, the store excludes its managed model copies and partial downloads from
backup. It leaves the original import directory and caller-owned root alone.
Hosts should explain model sizes and sources before starting a download, offer
removal and assess the services' data practices in their own privacy disclosures.
The Rust model store only imports files supplied by the caller.

## Apple integration

The [native library manifest](apple/AVIDCore/PrivacyInfo.xcprivacy) and
[Swift package manifest](apple/AVIDTranscription/Sources/AVIDTranscription/Resources/PrivacyInfo.xcprivacy)
describe file metadata access for app-managed files (`C617.1`) and files the
user granted access to (`3B52.1`). The media probe cache uses file identity and
modification time to invalidate stale entries. The model store checks paths and
sizes during import, verification and download resumption. Hosts must keep
external file access within the user's grants.

SwiftPM processes the transcription resource automatically. For Core's raw
static library or library-only XCFramework, include the native manifest in the
static framework target's resources. A bare archive cannot embed a resource.
The development iOS host copies this file into its bundle. Review the final
archive, including providers, with Xcode's privacy report. See the
[Apple distribution checklist](docs/linked-artifacts.md#apple-store-distribution).
