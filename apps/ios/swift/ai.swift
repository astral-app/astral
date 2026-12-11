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

public typealias AstralAiToolCall = @convention(c) (UInt64, UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>?
public typealias AstralAiToolAnswerFree = @convention(c) (UnsafeMutablePointer<CChar>?) -> Void

private struct GenerationSpec {
    var schema: [String: Any]?
    var tools: [[String: Any]]

    init(json: String) {
        let parsed = (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] ?? [:]
        schema = parsed["schema"] as? [String: Any]
        tools = parsed["tools"] as? [[String: Any]] ?? []
    }
}

#if canImport(FoundationModels)
@available(iOS 26.0, *)
private enum SchemaReader {
    static func dynamic(_ schema: [String: Any], name: String) -> DynamicGenerationSchema {
        let description = schema["description"] as? String

        if let choices = schema["enum"] as? [String], !choices.isEmpty {
            return DynamicGenerationSchema(name: name, description: description, anyOf: choices)
        }

        switch schema["type"] as? String {
        case "object":
            let required = Set(schema["required"] as? [String] ?? [])
            let properties = (schema["properties"] as? [String: Any] ?? [:])
                .sorted { $0.key < $1.key }
                .map { key, value in
                    DynamicGenerationSchema.Property(
                        name: key,
                        description: (value as? [String: Any])?["description"] as? String,
                        schema: dynamic(value as? [String: Any] ?? [:], name: "\(name)_\(key)"),
                        isOptional: !required.contains(key)
                    )
                }
            return DynamicGenerationSchema(name: name, description: description, properties: properties)
        case "array":
            return DynamicGenerationSchema(
                arrayOf: dynamic(schema["items"] as? [String: Any] ?? [:], name: "\(name)_item"),
                minimumElements: schema["minItems"] as? Int,
                maximumElements: schema["maxItems"] as? Int
            )
        case "integer":
            return DynamicGenerationSchema(type: Int.self)
        case "number":
            return DynamicGenerationSchema(type: Double.self)
        case "boolean":
            return DynamicGenerationSchema(type: Bool.self)
        default:
            return DynamicGenerationSchema(type: String.self)
        }
    }

    static func generation(_ schema: [String: Any], name: String) throws -> GenerationSchema {
        try GenerationSchema(root: dynamic(schema, name: name), dependencies: [])
    }
}

@available(iOS 26.0, *)
private struct PluginTool: Tool {
    typealias Arguments = GeneratedContent

    let request: UInt64
    let name: String
    let description: String
    let parameters: GenerationSchema
    let invoke: AstralAiToolCall
    let release: AstralAiToolAnswerFree

    func call(arguments: GeneratedContent) async throws -> String {
        let answer = name.withCString { namePointer in
            arguments.jsonString.withCString { argumentsPointer in
                invoke(request, namePointer, argumentsPointer)
            }
        }
        defer { release(answer) }

        return answer.map { String(cString: $0) } ?? ""
    }
}

@available(iOS 26.0, *)
private func pluginTools(
    _ spec: GenerationSpec,
    request: UInt64,
    invoke: @escaping AstralAiToolCall,
    release: @escaping AstralAiToolAnswerFree
) throws -> [any Tool] {
    try spec.tools.compactMap { tool in
        guard let name = tool["name"] as? String, let description = tool["description"] as? String else {
            return nil
        }

        return PluginTool(
            request: request,
            name: name,
            description: description,
            parameters: try SchemaReader.generation(tool["parameters"] as? [String: Any] ?? ["type": "object"], name: name),
            invoke: invoke,
            release: release
        )
    }
}
#endif

@_cdecl("astral_ai_generate")
public func astralAiGenerate(
    _ request: UInt64,
    _ prompt: UnsafePointer<CChar>,
    _ instructions: UnsafePointer<CChar>?,
    _ maximumTokens: Int32,
    _ specification: UnsafePointer<CChar>?,
    _ callback: AstralAiFinished,
    _ toolCall: AstralAiToolCall,
    _ toolAnswerFree: AstralAiToolAnswerFree
) {
    let promptText = String(cString: prompt)
    let instructionText = instructions.map { String(cString: $0) } ?? ""
    let spec = GenerationSpec(json: specification.map { String(cString: $0) } ?? "{}")

    #if canImport(FoundationModels)
    guard #available(iOS 26.0, *) else {
        finish(callback, request, text: nil, error: "on-device models need iOS 26 or later")
        return
    }

    Task.detached {
        do {
            let tools = try pluginTools(spec, request: request, invoke: toolCall, release: toolAnswerFree)
            let session = LanguageModelSession(
                tools: tools,
                instructions: instructionText.isEmpty ? nil : instructionText
            )
            let options = maximumTokens > 0
                ? GenerationOptions(maximumResponseTokens: Int(maximumTokens))
                : GenerationOptions()

            if let schema = spec.schema {
                let generation = try SchemaReader.generation(schema, name: "Answer")
                let response = try await session.respond(to: promptText, schema: generation, options: options)
                finish(callback, request, text: response.content.jsonString, error: nil)
            } else {
                let response = try await session.respond(to: promptText, options: options)
                finish(callback, request, text: response.content, error: nil)
            }
        } catch {
            finish(callback, request, text: nil, error: String(describing: error))
        }
    }
    #else
    finish(callback, request, text: nil, error: "on-device models need iOS 26 or later")
    #endif
}
