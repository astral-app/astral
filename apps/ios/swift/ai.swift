import Foundation

#if canImport(FoundationModels)
import FoundationModels
#endif

private enum Availability: Int32 {
    case available = 0
    case unsupportedSystem = 1
    case deviceNotEligible = 2
    case intelligenceOff = 3
    case modelNotReady = 4
    case unavailable = 5
}

func ai_availability() -> Int32 {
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

    func call(arguments: GeneratedContent) async throws -> String {
        ai_tool_call(request, name, arguments.jsonString).toString()
    }
}

@available(iOS 26.0, *)
private func pluginTools(_ spec: GenerationSpec, request: UInt64) throws -> [any Tool] {
    try spec.tools.compactMap { tool in
        guard let name = tool["name"] as? String, let description = tool["description"] as? String else {
            return nil
        }

        return PluginTool(
            request: request,
            name: name,
            description: description,
            parameters: try SchemaReader.generation(tool["parameters"] as? [String: Any] ?? ["type": "object"], name: name)
        )
    }
}
#endif

func ai_generate(
    request: UInt64,
    prompt: RustString,
    instructions: RustString,
    maximum_tokens: Int32,
    specification: RustString
) {
    let promptText = prompt.toString()
    let instructionText = instructions.toString()
    let spec = GenerationSpec(json: specification.toString())

    #if canImport(FoundationModels)
    guard #available(iOS 26.0, *) else {
        ai_finished(request, nil, "on-device models need iOS 26 or later")
        return
    }

    Task.detached {
        do {
            let tools = try pluginTools(spec, request: request)
            let session = LanguageModelSession(
                tools: tools,
                instructions: instructionText.isEmpty ? nil : instructionText
            )
            let options = maximum_tokens > 0
                ? GenerationOptions(maximumResponseTokens: Int(maximum_tokens))
                : GenerationOptions()

            if let schema = spec.schema {
                let generation = try SchemaReader.generation(schema, name: "Answer")
                let response = try await session.respond(to: promptText, schema: generation, options: options)
                ai_finished(request, response.content.jsonString, nil)
            } else {
                let response = try await session.respond(to: promptText, options: options)
                ai_finished(request, response.content, nil)
            }
        } catch {
            ai_finished(request, nil, String(describing: error))
        }
    }
    #else
    ai_finished(request, nil, "on-device models need iOS 26 or later")
    #endif
}
