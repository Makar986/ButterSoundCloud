package io.github.makar986.buttersoundcloud.data

data class Track(
    val id: Long,
    val title: String,
    val artist: String,
    val durationMs: Long,
    val fullDurationMs: Long?,
    val policy: String?,
    val isSnipped: Boolean,
    /** URL транскодинга api-v2 (…/stream/hls или …/stream/progressive), НЕ прямой URL аудио. */
    val transcodingUrl: String?,
    val isHls: Boolean,
    val artworkUrl: String?,
    val permalinkUrl: String?,
    val trackAuthorization: String?,
) {
    /** Порт SoundCloudTrack::is_region_restricted из десктопной версии. */
    val isRegionRestricted: Boolean
        get() = isSnipped ||
            policy == "SNIP" ||
            durationMs in 29_000..31_500 ||
            transcodingUrl?.contains("/preview/") == true ||
            (fullDurationMs != null && fullDurationMs > durationMs && durationMs <= 35_000)

    fun artwork(size: ArtSize): String? = artworkUrl?.replace("-large.", "-${size.suffix}.")
}

enum class ArtSize(val suffix: String) { SMALL("t120x120"), LARGE("t500x500") }

data class Playlist(
    val id: Long,
    val title: String,
    val author: String,
    val trackCount: Int,
    val artworkUrl: String?,
    val permalinkUrl: String?,
)

data class UserProfile(
    val id: Long,
    val username: String,
    val fullName: String?,
    val avatarUrl: String?,
    val likesCount: Int,
    val playlistLikesCount: Int,
)

class ApiException(message: String, val code: Int = 0) : Exception(message) {
    val isDataDome: Boolean get() = code == 403
}
