import Foundation

typealias Object = [String: Any]

struct CoreError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

enum Core {
    static let io = DispatchQueue(label: "dev.reveal.kuarsa.vault", qos: .userInitiated)

    @discardableResult
    static func call(_ operation: String, _ params: Object = [:]) throws -> Object {
        var request = params
        request["op"] = operation
        let data = try JSONSerialization.data(withJSONObject: request)
        let json = String(decoding: data, as: UTF8.self)
        guard let buffer = json.withCString({ kuarsa_call($0) }) else {
            throw CoreError(message: "No reply from Kuarsa")
        }
        defer { kuarsa_free(buffer) }
        let reply = Data(bytes: buffer, count: strlen(buffer))
        guard let fields = try JSONSerialization.jsonObject(with: reply) as? Object else {
            throw CoreError(message: "Unexpected reply from Kuarsa")
        }
        if let message = fields["error"] as? String { throw CoreError(message: message) }
        return fields
    }
}
