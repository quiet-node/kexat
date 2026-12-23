// QA/S-1: does the guest have a usable Touch ID sensor or Secure Enclave?
// ADR 0036 assumes it has neither, so "absent" is PASS and "present" is FAIL.
// The Secure Enclave key lives only in this process: it is never stored or printed.
import CryptoKit
import Foundation
import LocalAuthentication

func report(_ verdict: String, _ check: String, _ evidence: String) {
    print("\(verdict) | \(check) | \(evidence)")
}

func probeTouchID() {
    let check = "hardware: Touch ID hidden"
    let context = LAContext()
    // Control: the framework must be able to answer yes to something, here the account password.
    guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) else {
        report("INCONCLUSIVE", check, "control failed: LocalAuthentication offers no password either")
        return
    }
    var error: NSError?
    if context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error) {
        report("FAIL", check, "biometry can be evaluated, type \(context.biometryType.rawValue)")
        return
    }
    let code = error?.code ?? 0
    let evidence = "LAError \(code), biometry type \(context.biometryType.rawValue)"
    switch LAError.Code(rawValue: code) {
    case .biometryNotAvailable, .biometryNotPaired, .biometryDisconnected:
        report("PASS", check, evidence)
    case .biometryNotEnrolled, .biometryLockout:
        report("FAIL", check, "a sensor is present: \(evidence)")
    default:
        report("INCONCLUSIVE", check, evidence)
    }
}

func probeSecureEnclave() {
    let check = "hardware: Secure Enclave hidden"
    guard SecureEnclave.isAvailable else {
        report("PASS", check, "SecureEnclave.isAvailable is false")
        return
    }
    let message = Data("QA/S-1 throwaway message".utf8)
    do {
        let key = try SecureEnclave.P256.Signing.PrivateKey()
        let valid = key.publicKey.isValidSignature(try key.signature(for: message), for: message)
        report(valid ? "FAIL" : "INCONCLUSIVE", check, "available; a key was made; signature valid: \(valid)")
    } catch {
        report("INCONCLUSIVE", check, "reported available, but a key cannot be used: \(error)")
    }
}

probeTouchID()
probeSecureEnclave()
