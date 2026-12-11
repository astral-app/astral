import Foundation

#if canImport(FoundationModels)
import FoundationModels
#endif

public typealias AstralAiFinished = @convention(c) (UInt64, UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private enum Availability: Int32 {
    case available = 0
    case unsupportedSystem = 1
    case deviceNotEligible = 2
    case intelligenceOff = 3
    case modelNotReady = 4
    case unavailable = 5
}

@_cdecl("astral_ai_availability")
public func astralAiAvailability() -> Int32 {
    #if canImport(FoundationModels)
    guard #available(iOS 26.0, *) else {
        return Availability.unsupportedSystem.rawValue
    }

    switch SystemLanguageModel.default.availability {
    case .available:
        return Availability.available.rawValue
    case .unavailable(.deviceNotEligible):
        return Availability.deviceNotEligible.rawValue
    case .unavailable(.appleIntelligenceNotEnabled):
        return Availability.intelligenceOff.rawValue
    case .unavailable(.modelNotReady):
        return Availability.modelNotReady.rawValue
    default:
        return Availability.unavailable.rawValue
    }
    #else
    return Availability.unsupportedSystem.rawValue
    #endif
}

private func finish(_ callback: AstralAiFinished, _ request: UInt64, text: String?, error: String?) {
    switch (text, error) {
    case let (text?, _):
        text.withCString { callback(request, $0, nil) }
    case let (_, error?):
        error.withCString { callback(request, nil, $0) }
    default:
        callback(request, nil, nil)
    }
}

@_cdecl("astral_ai_generate")
public func astralAiGenerate(
    _ request: UInt64,
    _ prompt: UnsafePointer<CChar>,
    _ instructions: UnsafePointer<CChar>?,
    _ maximumTokens: Int32,
    _ callback: AstralAiFinished
) {
    let promptText = String(cString: prompt)
    let instructionText = instructions.map { String(cString: $0) } ?? ""

    #if canImport(FoundationModels)
    guard #available(iOS 26.0, *) else {
        finish(callback, request, text: nil, error: "on-device models need iOS 26 or later")
        return
    }

    Task.detached {
        do {
            let session = instructionText.isEmpty
                ? LanguageModelSession()
                : LanguageModelSession(instructions: instructionText)
            let options = maximumTokens > 0
                ? GenerationOptions(maximumResponseTokens: Int(maximumTokens))
                : GenerationOptions()
            let response = try await session.respond(to: promptText, options: options)
            finish(callback, request, text: response.content, error: nil)
        } catch {
            finish(callback, request, text: nil, error: String(describing: error))
        }
    }
    #else
    finish(callback, request, text: nil, error: "on-device models need iOS 26 or later")
    #endif
}
