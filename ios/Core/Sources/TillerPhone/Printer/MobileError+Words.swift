import TillerMobile

extension MobileError {
    public var words: String {
        switch self {
        case .NotAnAddress(let words), .EmptyCredential(let words), .LikenessNotUnderstood(let words),
            .UnprotectedAway(let words), .UnfitAuthority(let words), .LinkNotStarted(let words), .Cloudflare(let words),
            .ThreadNotStarted(let words),
            .NotANumber(let words), .NotAScale(let words), .SetupNotBuilt(let words), .NotAPath(let words),
            .UnknownSetting(let words), .NoSuchChoice(let words), .UsernameMissing(let words),
            .PasswordMissing(let words), .ApiKeyMissing(let words), .ZoneOutOfReason(let words),
            .SignInNotUnderstood(let words),
            .UnknownCameraSetting(let words), .NoSuchCameraChoice(let words), .UnfitCameraName(let words),
            .NotAPictureSize(let words), .NotAColour(let words), .HeldBack(let words):
            words
        }
    }
}

func wordsOf(_ error: any Error) -> String {
    (error as? MobileError)?.words ?? error.localizedDescription
}
