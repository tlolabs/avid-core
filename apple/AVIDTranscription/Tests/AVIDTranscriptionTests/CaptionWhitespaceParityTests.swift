import XCTest
@testable import AVIDTranscription

final class CaptionWhitespaceParityTests: XCTestCase {
    func testUntimedWhitespaceInAnEmptySegmentDoesNotBlockCaptions() throws {
        let source = try Transcript(
            segments: [
                TranscriptSegment(text: " \n", words: [TranscriptWord(text: " \t")]),
                TranscriptSegment(text: "Ready.", words: [
                    TranscriptWord(text: "Ready.", startSeconds: 1, endSeconds: 1.5)
                ])
            ],
            language: "en",
            provenance: TranscriptProvenance(engineID: "test", modelID: "fixture")
        )
        XCTAssertTrue(source.hasCompleteWordTiming)
        let cues = try CaptionBuilder.cues(from: source)
        XCTAssertEqual(cues.map(\.text), ["Ready."])
        XCTAssertEqual(cues.map(\.startSeconds), [1])
        XCTAssertEqual(cues.map(\.endSeconds), [1.5])
        XCTAssertEqual(cues.first?.words.count, 1)
    }

    func testUntimedVisibleWordStillRequiresExplicitAlignment() throws {
        let source = try Transcript(
            segments: [TranscriptSegment(text: "Visible", words: [TranscriptWord(text: "Visible")])],
            language: "en",
            provenance: TranscriptProvenance(engineID: "test", modelID: "fixture")
        )
        XCTAssertFalse(source.hasCompleteWordTiming)
        XCTAssertThrowsError(try CaptionBuilder.cues(from: source))
    }
}
