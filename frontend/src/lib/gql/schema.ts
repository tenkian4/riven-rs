export type Maybe<T> = T | null;
export type InputMaybe<T> = Maybe<T>;
/** All built-in and custom scalars, mapped to their actual values */
export type Scalars = {
  ID: { input: string; output: string; }
  String: { input: string; output: string; }
  Boolean: { input: boolean; output: boolean; }
  Int: { input: number; output: number; }
  Float: { input: number; output: number; }
  /**
   * Implement the DateTime<Utc> scalar
   *
   * The input/output is a string in RFC3339 format.
   */
  DateTime: { input: unknown; output: unknown; }
  /** A scalar that can represent any JSON value. */
  JSON: { input: unknown; output: unknown; }
  /**
   * ISO 8601 calendar date without timezone.
   * Format: %Y-%m-%d
   *
   * # Examples
   *
   * * `1994-11-13`
   * * `2000-02-24`
   */
  NaiveDate: { input: unknown; output: unknown; }
};

export type ActivePlaybackSession = {
  clientName?: Maybe<Scalars['String']['output']>;
  deviceName?: Maybe<Scalars['String']['output']>;
  durationSeconds?: Maybe<Scalars['Int']['output']>;
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  /**
   * Artwork for the item, as a path on this riven instance — fetch it from
   * here, not from the media server.
   */
  imageUrl?: Maybe<Scalars['String']['output']>;
  itemTitle: Scalars['String']['output'];
  itemType?: Maybe<Scalars['String']['output']>;
  parentTitle?: Maybe<Scalars['String']['output']>;
  playbackMethod: PlaybackMethod;
  playbackState: PlaybackState;
  positionSeconds?: Maybe<Scalars['Int']['output']>;
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  server: Scalars['String']['output'];
  userName?: Maybe<Scalars['String']['output']>;
};

/** One thing that happened to an item. */
export type ActivityEvent = {
  at: Scalars['DateTime']['output'];
  /** What happened in words (an error message, "Found 12 releases", …). */
  detail?: Maybe<Scalars['String']['output']>;
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  id: Scalars['Int']['output'];
  /** `movie`, `show`, `season` or `episode`. */
  itemType: Scalars['String']['output'];
  kind: ActivityKind;
  /**
   * `movie` or `show`: the details page this links to. `null` once the item
   * has been removed.
   */
  linkType?: Maybe<Scalars['String']['output']>;
  mediaItemId: Scalars['Int']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  /**
   * The title to show: the show's for a season or episode. Pair it with
   * `seasonNumber` / `episodeNumber`.
   */
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
};

/** What happened. */
export type ActivityKind =
  /** A download finished. */
  | 'DOWNLOADED'
  /** A download failed. */
  | 'DOWNLOAD_FAILED'
  /** Looking the item up in the metadata source failed. */
  | 'INDEX_FAILED'
  /** A scrape found nothing new. */
  | 'NO_RELEASES'
  /** Someone asked for the item. */
  | 'REQUESTED'
  /** A scrape found releases. */
  | 'SCRAPED'
  /** A scrape errored. */
  | 'SCRAPE_FAILED';

export type ActivityPage = {
  items: Array<ActivityEvent>;
  page: Scalars['Int']['output'];
  pageSize: Scalars['Int']['output'];
  total: Scalars['Int']['output'];
};

export type AnilistListItem = {
  id: Scalars['Int']['output'];
  mediaType: Scalars['String']['output'];
  posterPath?: Maybe<Scalars['String']['output']>;
  title: Scalars['String']['output'];
  year: Scalars['String']['output'];
};

export type AnilistPage = {
  page: Scalars['Int']['output'];
  results: Array<AnilistListItem>;
};

export type AudioTrack = {
  channels?: Maybe<Scalars['Int']['output']>;
  codec?: Maybe<Scalars['String']['output']>;
  language?: Maybe<Scalars['String']['output']>;
};

/** A profile whose files are partly below its upgrade cutoff. */
export type BelowCutoff = {
  below: Scalars['Int']['output'];
  cutoff: Scalars['String']['output'];
  files: Scalars['Int']['output'];
  profile: Scalars['String']['output'];
};

/**
 * One release and everything it is blacklisted for (under the query's filter).
 * A season pack blacklisted for nine episodes is one of these.
 */
export type BlacklistedRelease = {
  /** How many items (movies, shows, seasons, episodes) it is blacklisted for. */
  entryCount: Scalars['Int']['output'];
  episodeCount: Scalars['Int']['output'];
  fileSizeBytes?: Maybe<Scalars['Int']['output']>;
  infoHash: Scalars['String']['output'];
  /** The first (alphabetically) title it applies to; see `titleCount`. */
  itemTitle: Scalars['String']['output'];
  movieCount: Scalars['Int']['output'];
  /** Of those, how many are permanent. Fewer than `entryCount` means a mix. */
  permanentCount: Scalars['Int']['output'];
  rank?: Maybe<Scalars['Int']['output']>;
  /** Each distinct recorded reason. Empty when none was recorded. */
  reasons: Array<Scalars['String']['output']>;
  /** The release's name as the scraper saw it. */
  releaseTitle?: Maybe<Scalars['String']['output']>;
  seasonCount: Scalars['Int']['output'];
  showCount: Scalars['Int']['output'];
  /** Usenet (NZB) or torrent. */
  source: StreamSource;
  streamId: Scalars['Int']['output'];
  /** How many distinct movies/shows the entries belong to. */
  titleCount: Scalars['Int']['output'];
};

export type BlacklistedReleasePage = {
  items: Array<BlacklistedRelease>;
  page: Scalars['Int']['output'];
  pageSize: Scalars['Int']['output'];
  /** Releases matching the filter. */
  total: Scalars['Int']['output'];
  /** Individual (item, release) entries matching it; what a bulk removal clears. */
  totalEntries: Scalars['Int']['output'];
};

/** One blacklisted release for one item. */
export type BlacklistedStream = {
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  fileSizeBytes?: Maybe<Scalars['Int']['output']>;
  infoHash: Scalars['String']['output'];
  /**
   * The title to show: the show's for a season or episode, else the movie's
   * or show's own. Pair it with `seasonNumber` / `episodeNumber`.
   */
  itemTitle: Scalars['String']['output'];
  /** `movie`, `show`, `season` or `episode`. */
  itemType: Scalars['String']['output'];
  mediaItemId: Scalars['Int']['output'];
  /** Survives the item's next scrape. Temporary entries are cleared by it. */
  permanent: Scalars['Boolean']['output'];
  rank?: Maybe<Scalars['Int']['output']>;
  /**
   * Why it was blacklisted, in plain words. `null` for entries made before
   * reasons were recorded.
   */
  reason?: Maybe<Scalars['String']['output']>;
  /** The release's name as the scraper saw it. */
  releaseTitle?: Maybe<Scalars['String']['output']>;
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  /** Usenet (NZB) or torrent. */
  source: StreamSource;
  streamId: Scalars['Int']['output'];
};

/** Identifies one blacklist entry: a release blacklisted for an item. */
export type BlacklistedStreamKey = {
  mediaItemId: Scalars['Int']['input'];
  streamId: Scalars['Int']['input'];
};

export type BlacklistedStreamPage = {
  items: Array<BlacklistedStream>;
  page: Scalars['Int']['output'];
  pageSize: Scalars['Int']['output'];
  total: Scalars['Int']['output'];
};

/** One cache's live figures. */
export type CacheHealth = {
  bytesMax: Scalars['Int']['output'];
  bytesUsed: Scalars['Int']['output'];
  entries: Scalars['Int']['output'];
  /** Over all lookups since start, 0.0–1.0. */
  hitRate: Scalars['Float']['output'];
  hits: Scalars['Int']['output'];
  misses: Scalars['Int']['output'];
  /** `read-ahead`, `nzb-meta`, `segment` or `segment-sizes`. */
  name: Scalars['String']['output'];
};

export type CalendarEntry = {
  airedAt?: Maybe<Scalars['String']['output']>;
  airedAtUtc?: Maybe<Scalars['String']['output']>;
  episode?: Maybe<Scalars['Int']['output']>;
  episodeTitle?: Maybe<Scalars['String']['output']>;
  itemId: Scalars['Int']['output'];
  itemType: Scalars['String']['output'];
  lastState: Scalars['String']['output'];
  network?: Maybe<Scalars['String']['output']>;
  posterPath?: Maybe<Scalars['String']['output']>;
  season?: Maybe<Scalars['Int']['output']>;
  showTitle: Scalars['String']['output'];
  streamingAt?: Maybe<Scalars['String']['output']>;
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
};

/**
 * Something a caller may be allowed to do.
 *
 * One variant per *action*, following riven-ts's access-control statements
 * (`item: ["request", "delete", "reset", "pause", "retry", "scrape"]`) rather
 * than a single "manage the library" lump. The distinction earns its keep the
 * moment you want a role that can retry a failed grab but not delete anything.
 *
 * riven-ts declared these in the frontend and enforced none of them — its
 * GraphQL server had no auth at all. Here they gate the resolvers.
 *
 * [`Capability::minimum_role`] is the *only* place a threshold is written down.
 * Both halves of authorisation read it: the guards that reject a mutation, and
 * the `viewer` query the UI renders from. They cannot disagree, because there
 * is nothing to disagree with.
 */
export type Capability =
  | 'DELETE_ITEMS'
  /** Settings, profiles, indexing and setup — riven-ts's `adminAc` statements. */
  | 'MANAGE_SETTINGS'
  | 'PAUSE_ITEMS'
  /** Ask for something to be added. The only action an ordinary user has. */
  | 'REQUEST_ITEMS'
  | 'RESET_ITEMS'
  | 'RETRY_ITEMS'
  /**
   * Find and choose a release: manual scrape, stream discovery, and the
   * download that commits the chosen one.
   */
  | 'SCRAPE_ITEMS';

export type CastMember = {
  character?: Maybe<Scalars['String']['output']>;
  /** `tmdb` or `tvdb` — which indexer this person can be looked up in. */
  externalSource: Scalars['String']['output'];
  id: Scalars['Int']['output'];
  name: Scalars['String']['output'];
  profilePath?: Maybe<Scalars['String']['output']>;
};

export type ContentRating =
  | 'G'
  | 'NC_17'
  | 'PG'
  | 'PG_13'
  | 'R'
  | 'TV_14'
  | 'TV_G'
  | 'TV_MA'
  | 'TV_PG'
  | 'TV_Y'
  | 'TV_Y7';

export type DailyDownload = {
  day: Scalars['NaiveDate']['output'];
  files: Scalars['Int']['output'];
  /** `usenet`, or the debrid store's name. */
  source: Scalars['String']['output'];
};

export type DebridUserInfo = {
  cooldownUntil?: Maybe<Scalars['String']['output']>;
  email?: Maybe<Scalars['String']['output']>;
  points?: Maybe<Scalars['Int']['output']>;
  premiumUntil?: Maybe<Scalars['String']['output']>;
  store: Scalars['String']['output'];
  subscriptionStatus?: Maybe<Scalars['String']['output']>;
  totalDownloadedBytes?: Maybe<Scalars['Int']['output']>;
  username?: Maybe<Scalars['String']['output']>;
};

export type Diagnosis = {
  blacklistedStreams: Scalars['Int']['output'];
  /** What was found, in order. */
  details: Array<Scalars['String']['output']>;
  failedAttempts: Scalars['Int']['output'];
  /** The last search's numbers. `null` if it predates reports or never ran. */
  funnel?: Maybe<ScrapeFunnel>;
  /** The most likely reason, in one line. */
  headline: Scalars['String']['output'];
  /** Releases attached to the item / still usable / blacklisted for it. */
  linkedStreams: Scalars['Int']['output'];
  /** Failed searches before Riven gives up; `0` means no limit. */
  maxAttempts: Scalars['Int']['output'];
  severity: DiagnosisSeverity;
  /** What a person could try. */
  suggestions: Array<Scalars['String']['output']>;
  usableStreams: Scalars['Int']['output'];
};

export type DiagnosisSeverity =
  /** Nothing wrong: fine, or not time yet. */
  | 'INFO'
  /** Something is broken or Riven has given up. */
  | 'PROBLEM'
  /** Something a person can probably change is stopping it. */
  | 'WARNING';

export type DiscoveredStream = {
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  fileSizeBytes?: Maybe<Scalars['Int']['output']>;
  infoHash: Scalars['String']['output'];
  isCached: Scalars['Boolean']['output'];
  itemType: MediaItemType;
  key: Scalars['String']['output'];
  magnet: Scalars['String']['output'];
  parsedData?: Maybe<Scalars['JSON']['output']>;
  /**
   * When the indexer published the release; `None` for sources that don't
   * report it (torrent addons, manually-pasted magnets/NZBs).
   */
  publishedAt?: Maybe<Scalars['DateTime']['output']>;
  rank?: Maybe<Scalars['Int']['output']>;
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  title: Scalars['String']['output'];
};

/** Episode with its primary filesystem entry (media file only). */
export type EpisodeFull = {
  absoluteNumber?: Maybe<Scalars['Int']['output']>;
  activeStreamId?: Maybe<Scalars['Int']['output']>;
  /**
   * Who is responsible for this item existing, for display next to other
   * item metadata. See [`super::item_requests::resolve_added_by`] for the
   * full rules — `None` only for an item with no linked request at all
   * (e.g. `discoverItem`, which never creates one).
   */
  addedBy?: Maybe<Scalars['String']['output']>;
  airedAt?: Maybe<Scalars['NaiveDate']['output']>;
  airedAtUtc?: Maybe<Scalars['DateTime']['output']>;
  aliases?: Maybe<Scalars['JSON']['output']>;
  contentRating?: Maybe<ContentRating>;
  country?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  failedAttempts: Scalars['Int']['output'];
  filesystemEntries: Array<FileSystemEntry>;
  filesystemEntry?: Maybe<FileSystemEntry>;
  fullTitle?: Maybe<Scalars['String']['output']>;
  genres?: Maybe<Scalars['JSON']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  indexedAt?: Maybe<Scalars['DateTime']['output']>;
  isAnime: Scalars['Boolean']['output'];
  isRequested: Scalars['Boolean']['output'];
  isSpecial?: Maybe<Scalars['Boolean']['output']>;
  itemRequestId?: Maybe<Scalars['Int']['output']>;
  itemType: MediaItemType;
  language?: Maybe<Scalars['String']['output']>;
  lastScrapeAttemptAt?: Maybe<Scalars['DateTime']['output']>;
  /**
   * Set once a Manual Scrape (a picked discovery result, a pasted
   * magnet/hash, or a pasted NZB URL) resolves this item. Opts it out of
   * `get_pending_items_for_retry`'s automatic re-scrape loop, since the
   * user has already made the pick that loop exists to make on its own.
   */
  manualScrapeOnly: Scalars['Boolean']['output'];
  network?: Maybe<Scalars['String']['output']>;
  networkTimezone?: Maybe<Scalars['String']['output']>;
  parentId?: Maybe<Scalars['Int']['output']>;
  /**
   * Absolute artwork URL. The column holds a bare path for anything indexed
   * before the plugins normalised what they wrote, so it is resolved here
   * rather than in each client.
   */
  posterPath?: Maybe<Scalars['String']['output']>;
  rating?: Maybe<Scalars['Float']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  scrapedAt?: Maybe<Scalars['DateTime']['output']>;
  scrapedTimes: Scalars['Int']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  showStatus?: Maybe<ShowStatus>;
  state: MediaItemState;
  /** Movies only: the earliest Digital/Physical release date TMDB lists. */
  streamingAt?: Maybe<Scalars['NaiveDate']['output']>;
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

/** Lightweight episode state used for live state subscriptions. */
export type EpisodeState = {
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  id: Scalars['Int']['output'];
  state: MediaItemState;
};

export type EpisodeSummary = {
  absoluteNumber?: Maybe<Scalars['Int']['output']>;
  aired?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  image?: Maybe<Scalars['String']['output']>;
  name?: Maybe<Scalars['String']['output']>;
  number?: Maybe<Scalars['Int']['output']>;
  overview?: Maybe<Scalars['String']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  seasonNumber?: Maybe<Scalars['Int']['output']>;
};

export type ExternalId = {
  id: Scalars['String']['output'];
  source: Scalars['String']['output'];
};

/** Live health probe result for a single `filesystem_entries` media row. */
export type FileHealthResult = {
  detail: Scalars['String']['output'];
  entryId: Scalars['Int']['output'];
  filename: Scalars['String']['output'];
  httpStatus?: Maybe<Scalars['Int']['output']>;
  itemLabel?: Maybe<Scalars['String']['output']>;
  kind: ItemHealthKind;
  mediaItemId: Scalars['Int']['output'];
  missingPct?: Maybe<Scalars['Float']['output']>;
  missingSegments?: Maybe<Scalars['Int']['output']>;
  provider?: Maybe<Scalars['String']['output']>;
  sampledSegments?: Maybe<Scalars['Int']['output']>;
  status: ItemHealthStatus;
  streamRefreshed: Scalars['Boolean']['output'];
  totalSegments?: Maybe<Scalars['Int']['output']>;
};

export type FileSystemEntry = {
  createdAt: Scalars['DateTime']['output'];
  downloadUrl?: Maybe<Scalars['String']['output']>;
  entryType: FileSystemEntryType;
  fileHash?: Maybe<Scalars['String']['output']>;
  fileSize: Scalars['Int']['output'];
  id: Scalars['Int']['output'];
  language?: Maybe<Scalars['String']['output']>;
  libraryProfiles?: Maybe<Scalars['JSON']['output']>;
  mediaItemId: Scalars['Int']['output'];
  /**
   * The stored document, typed. A row written by an older build that is
   * missing fields still reads — every field defaults.
   */
  mediaMetadata?: Maybe<MediaMetadata>;
  opensubtitlesId?: Maybe<Scalars['String']['output']>;
  originalFilename?: Maybe<Scalars['String']['output']>;
  parentOriginalFilename?: Maybe<Scalars['String']['output']>;
  path: Scalars['String']['output'];
  pinError?: Maybe<Scalars['String']['output']>;
  pinPriority: Scalars['Int']['output'];
  pinState: Scalars['String']['output'];
  pinnedAt?: Maybe<Scalars['DateTime']['output']>;
  pinnedBytes: Scalars['Int']['output'];
  plugin?: Maybe<Scalars['String']['output']>;
  provider?: Maybe<Scalars['String']['output']>;
  providerDownloadId?: Maybe<Scalars['String']['output']>;
  /**
   * The profile this version was downloaded under, ready to display.
   * Built-in presets resolve to their label (`ultra_hd` → `Ultra HD`);
   * custom profiles keep the name the user gave them.
   */
  rankingProfileName?: Maybe<Scalars['String']['output']>;
  resolution?: Maybe<Scalars['String']['output']>;
  sourceId?: Maybe<Scalars['String']['output']>;
  sourceProvider?: Maybe<Scalars['String']['output']>;
  streamId?: Maybe<Scalars['Int']['output']>;
  streamUrl?: Maybe<Scalars['String']['output']>;
  subtitleContent?: Maybe<Scalars['String']['output']>;
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
  usenetFileIndex?: Maybe<Scalars['Int']['output']>;
  usenetInfoHash?: Maybe<Scalars['String']['output']>;
  videoFileSize?: Maybe<Scalars['Int']['output']>;
};

export type FileSystemEntryType =
  | 'MEDIA'
  | 'SUBTITLE';

export type Genre = {
  id: Scalars['Int']['output'];
  name: Scalars['String']['output'];
  /** TVDB only. */
  slug?: Maybe<Scalars['String']['output']>;
};

export type IdResolution = {
  id: Scalars['String']['output'];
  resolved: Scalars['Boolean']['output'];
};

/** Lifetime totals for one configured indexer. */
export type IndexerStats = {
  /** Capability probes (`t=caps`) issued. */
  capsQueries: Scalars['Int']['output'];
  /** The indexer's configured name, as it appears in the newznab settings. */
  indexer: Scalars['String']['output'];
  /**
   * Release searches issued, counted per request (a paged search is
   * several).
   */
  searchQueries: Scalars['Int']['output'];
  /**
   * Releases taken from this indexer that ingested and were picked as the
   * item's download.
   */
  successfulGrabs: Scalars['Int']['output'];
};

export type InstanceStatus = {
  /** Human-readable reasons setup can't be completed yet (empty when ready). */
  blockers: Array<Scalars['String']['output']>;
  enabledProfileCount: Scalars['Int']['output'];
  enabledValidPluginCount: Scalars['Int']['output'];
  /** Whether the minimum viable configuration exists to finish setup. */
  readyToComplete: Scalars['Boolean']['output'];
  setupCompleted: Scalars['Boolean']['output'];
};

export type ItemHealthKind =
  | 'DEBRID'
  | 'LOCAL'
  | 'UNKNOWN'
  | 'USENET';

/**
 * Live health check summary across all media files for a movie, episode,
 * season, or show.
 */
export type ItemHealthReport = {
  checkedFiles: Scalars['Int']['output'];
  files: Array<FileHealthResult>;
  healthyCount: Scalars['Int']['output'];
  mediaItemId: Scalars['Int']['output'];
  overallStatus: ItemHealthStatus;
  refreshedCount: Scalars['Int']['output'];
  totalFiles: Scalars['Int']['output'];
  truncated: Scalars['Boolean']['output'];
  unhealthyCount: Scalars['Int']['output'];
  unknownCount: Scalars['Int']['output'];
};

export type ItemHealthStatus =
  /** Confirmed playable: NNTP segments/header passed or debrid URL responded cleanly. */
  | 'HEALTHY'
  /** Cached debrid link expired or was absent, was freshly generated, and verified playable. */
  | 'REFRESHED'
  /** Confirmed broken: missing NNTP data, non-media header, uningested NZB, or dead debrid link. */
  | 'UNHEALTHY'
  /** Could not verify right now (provider unreachable, rate-limited, or missing source URL). */
  | 'UNKNOWN';

export type ItemRequest = {
  completedAt?: Maybe<Scalars['DateTime']['output']>;
  createdAt: Scalars['DateTime']['output'];
  externalRequestId?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  includeFutureSeasonsFrom?: Maybe<Scalars['Int']['output']>;
  isPartialRequest: Scalars['Boolean']['output'];
  requestType: ItemRequestType;
  requestedBy?: Maybe<Scalars['String']['output']>;
  seasons?: Maybe<Scalars['JSON']['output']>;
  state: ItemRequestState;
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
};

export type ItemRequestState =
  | 'COMPLETED'
  | 'FAILED'
  | 'ONGOING'
  | 'REQUESTED'
  /**
   * An existing request had additional seasons appended after it was
   * already completed/ongoing. Signals to the indexer that it should
   * re-process this show; the recompute pipeline will then transition it
   * back to its derived state (completed/ongoing/unreleased).
   */
  | 'REQUESTED_ADDITIONAL_SEASONS'
  | 'UNRELEASED';

export type ItemRequestType =
  | 'MOVIE'
  | 'SHOW';

export type ItemsPage = {
  items: Array<MediaItemListRow>;
  limit: Scalars['Int']['output'];
  page: Scalars['Int']['output'];
  totalItems: Scalars['Int']['output'];
  totalPages: Scalars['Int']['output'];
};

export type LabelTotal = {
  bytes: Scalars['Int']['output'];
  files: Scalars['Int']['output'];
  label: Scalars['String']['output'];
};

export type LibraryInsights = {
  downloads: Array<DailyDownload>;
  needsAttention: NeedsAttention;
  quality: QualityInsights;
  storage: StorageInsights;
  timeToAvailable: TimeToAvailable;
};

export type LibraryStats = {
  completed: Scalars['Int']['output'];
  completionRate: Scalars['Float']['output'];
  failed: Scalars['Int']['output'];
  incompleteItems: Scalars['Int']['output'];
  indexed: Scalars['Int']['output'];
  ongoing: Scalars['Int']['output'];
  partiallyCompleted: Scalars['Int']['output'];
  paused: Scalars['Int']['output'];
  scraped: Scalars['Int']['output'];
  totalEpisodes: Scalars['Int']['output'];
  totalItems: Scalars['Int']['output'];
  totalMovies: Scalars['Int']['output'];
  totalSeasons: Scalars['Int']['output'];
  totalShows: Scalars['Int']['output'];
  unreleased: Scalars['Int']['output'];
};

export type LogEntry = {
  /**
   * The line's structured fields (media item id, title, info hash, error,
   * …) as a JSON object, with `message` removed since it is exposed above.
   * Without these a log line reads as a sentence with no subject — "no
   * scraper returned any stream for this item", but which item?
   */
  fields?: Maybe<Scalars['String']['output']>;
  level?: Maybe<Scalars['String']['output']>;
  message?: Maybe<Scalars['String']['output']>;
  target?: Maybe<Scalars['String']['output']>;
  timestamp?: Maybe<Scalars['String']['output']>;
};

/**
 * A TMDB `/3/movie/{id}` payload (appended with `external_ids,images,
 * recommendations,similar,videos,credits,release_dates`) or a TVDB
 * `/series/{id}/extended` payload unwrapped from its `data` envelope.
 */
export type MediaDetails = {
  backdropPath?: Maybe<Scalars['String']['output']>;
  budget?: Maybe<Scalars['Int']['output']>;
  cast: Array<CastMember>;
  certification: Scalars['String']['output'];
  collection?: Maybe<MovieCollection>;
  crew: Array<CastMember>;
  episodeCount: Scalars['Int']['output'];
  episodes: Array<EpisodeSummary>;
  externalIds: Array<ExternalId>;
  formattedRuntime?: Maybe<Scalars['String']['output']>;
  genres: Array<Genre>;
  homepage?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  logo?: Maybe<Scalars['String']['output']>;
  originCountry: Array<Scalars['String']['output']>;
  originalLanguage?: Maybe<Scalars['String']['output']>;
  overview?: Maybe<Scalars['String']['output']>;
  posterPath?: Maybe<Scalars['String']['output']>;
  productionCompanies: Array<ProductionCompany>;
  /**
   * TVDB has no recommendation feed; the fields exist so the UI reads movies
   * and shows through one shape.
   */
  recommendations: Array<TmdbListItem>;
  releaseDate?: Maybe<Scalars['String']['output']>;
  revenue?: Maybe<Scalars['Int']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  seasons: Array<SeasonSummary>;
  similar: Array<TmdbListItem>;
  spokenLanguages: Array<SpokenLanguage>;
  status?: Maybe<Scalars['String']['output']>;
  /**
   * TMDB calls it `title`, TVDB `name`; the resolver has already replaced
   * TVDB's with the English translation, so neither needs choosing here.
   */
  title?: Maybe<Scalars['String']['output']>;
  /** A show carries TMDB's id among its remote ids; a movie is one. */
  tmdbId?: Maybe<Scalars['Int']['output']>;
  trailer?: Maybe<Trailer>;
  traktRecommendations: Array<TmdbListItem>;
  type: Scalars['String']['output'];
  /** TMDB scores out of 10; TVDB's `score` is its own scale. */
  voteAverage?: Maybe<Scalars['Float']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

export type MediaItem = {
  absoluteNumber?: Maybe<Scalars['Int']['output']>;
  activeStreamId?: Maybe<Scalars['Int']['output']>;
  /**
   * Who is responsible for this item existing, for display next to other
   * item metadata. See [`super::item_requests::resolve_added_by`] for the
   * full rules — `None` only for an item with no linked request at all
   * (e.g. `discoverItem`, which never creates one).
   */
  addedBy?: Maybe<Scalars['String']['output']>;
  airedAt?: Maybe<Scalars['NaiveDate']['output']>;
  airedAtUtc?: Maybe<Scalars['DateTime']['output']>;
  aliases?: Maybe<Scalars['JSON']['output']>;
  contentRating?: Maybe<ContentRating>;
  country?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  failedAttempts: Scalars['Int']['output'];
  fullTitle?: Maybe<Scalars['String']['output']>;
  genres?: Maybe<Scalars['JSON']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  indexedAt?: Maybe<Scalars['DateTime']['output']>;
  isAnime: Scalars['Boolean']['output'];
  isRequested: Scalars['Boolean']['output'];
  isSpecial?: Maybe<Scalars['Boolean']['output']>;
  itemRequestId?: Maybe<Scalars['Int']['output']>;
  itemType: MediaItemType;
  language?: Maybe<Scalars['String']['output']>;
  lastScrapeAttemptAt?: Maybe<Scalars['DateTime']['output']>;
  /**
   * Set once a Manual Scrape (a picked discovery result, a pasted
   * magnet/hash, or a pasted NZB URL) resolves this item. Opts it out of
   * `get_pending_items_for_retry`'s automatic re-scrape loop, since the
   * user has already made the pick that loop exists to make on its own.
   */
  manualScrapeOnly: Scalars['Boolean']['output'];
  network?: Maybe<Scalars['String']['output']>;
  networkTimezone?: Maybe<Scalars['String']['output']>;
  parentId?: Maybe<Scalars['Int']['output']>;
  /**
   * Absolute artwork URL. The column holds a bare path for anything indexed
   * before the plugins normalised what they wrote, so it is resolved here
   * rather than in each client.
   */
  posterPath?: Maybe<Scalars['String']['output']>;
  rating?: Maybe<Scalars['Float']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  scrapedAt?: Maybe<Scalars['DateTime']['output']>;
  scrapedTimes: Scalars['Int']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  showStatus?: Maybe<ShowStatus>;
  state: MediaItemState;
  /** Movies only: the earliest Digital/Physical release date TMDB lists. */
  streamingAt?: Maybe<Scalars['NaiveDate']['output']>;
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

/** Media item (movie or show) with filesystem entry and, for shows, full season/episode tree. */
export type MediaItemFull = {
  absoluteNumber?: Maybe<Scalars['Int']['output']>;
  activeStreamId?: Maybe<Scalars['Int']['output']>;
  /**
   * Who is responsible for this item existing, for display next to other
   * item metadata. See [`super::item_requests::resolve_added_by`] for the
   * full rules — `None` only for an item with no linked request at all
   * (e.g. `discoverItem`, which never creates one).
   */
  addedBy?: Maybe<Scalars['String']['output']>;
  airedAt?: Maybe<Scalars['NaiveDate']['output']>;
  airedAtUtc?: Maybe<Scalars['DateTime']['output']>;
  aliases?: Maybe<Scalars['JSON']['output']>;
  contentRating?: Maybe<ContentRating>;
  country?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  failedAttempts: Scalars['Int']['output'];
  filesystemEntries: Array<FileSystemEntry>;
  filesystemEntry?: Maybe<FileSystemEntry>;
  fullTitle?: Maybe<Scalars['String']['output']>;
  genres?: Maybe<Scalars['JSON']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  indexedAt?: Maybe<Scalars['DateTime']['output']>;
  isAnime: Scalars['Boolean']['output'];
  isRequested: Scalars['Boolean']['output'];
  isSpecial?: Maybe<Scalars['Boolean']['output']>;
  itemRequestId?: Maybe<Scalars['Int']['output']>;
  itemType: MediaItemType;
  language?: Maybe<Scalars['String']['output']>;
  lastScrapeAttemptAt?: Maybe<Scalars['DateTime']['output']>;
  /**
   * Set once a Manual Scrape (a picked discovery result, a pasted
   * magnet/hash, or a pasted NZB URL) resolves this item. Opts it out of
   * `get_pending_items_for_retry`'s automatic re-scrape loop, since the
   * user has already made the pick that loop exists to make on its own.
   */
  manualScrapeOnly: Scalars['Boolean']['output'];
  network?: Maybe<Scalars['String']['output']>;
  networkTimezone?: Maybe<Scalars['String']['output']>;
  parentId?: Maybe<Scalars['Int']['output']>;
  /**
   * Absolute artwork URL. The column holds a bare path for anything indexed
   * before the plugins normalised what they wrote, so it is resolved here
   * rather than in each client.
   */
  posterPath?: Maybe<Scalars['String']['output']>;
  rating?: Maybe<Scalars['Float']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  scrapedAt?: Maybe<Scalars['DateTime']['output']>;
  scrapedTimes: Scalars['Int']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  seasons: Array<SeasonFull>;
  showStatus?: Maybe<ShowStatus>;
  state: MediaItemState;
  /** Movies only: the earliest Digital/Physical release date TMDB lists. */
  streamingAt?: Maybe<Scalars['NaiveDate']['output']>;
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

export type MediaItemListRow = {
  absoluteNumber?: Maybe<Scalars['Int']['output']>;
  activeStreamId?: Maybe<Scalars['Int']['output']>;
  /**
   * Who is responsible for this item existing, for display next to other
   * item metadata. See [`super::item_requests::resolve_added_by`] for the
   * full rules — `None` only for an item with no linked request at all
   * (e.g. `discoverItem`, which never creates one).
   */
  addedBy?: Maybe<Scalars['String']['output']>;
  airedAt?: Maybe<Scalars['NaiveDate']['output']>;
  airedAtUtc?: Maybe<Scalars['DateTime']['output']>;
  aliases?: Maybe<Scalars['JSON']['output']>;
  contentRating?: Maybe<ContentRating>;
  country?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  failedAttempts: Scalars['Int']['output'];
  /**
   * Total downloaded media bytes belonging to this item (for shows/seasons,
   * summed across descendant episodes); `None` when nothing is downloaded.
   */
  fileSizeBytes?: Maybe<Scalars['Int']['output']>;
  fullTitle?: Maybe<Scalars['String']['output']>;
  genres?: Maybe<Scalars['JSON']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  indexedAt?: Maybe<Scalars['DateTime']['output']>;
  isAnime: Scalars['Boolean']['output'];
  isRequested: Scalars['Boolean']['output'];
  isSpecial?: Maybe<Scalars['Boolean']['output']>;
  itemRequestId?: Maybe<Scalars['Int']['output']>;
  itemType: MediaItemType;
  language?: Maybe<Scalars['String']['output']>;
  lastScrapeAttemptAt?: Maybe<Scalars['DateTime']['output']>;
  /**
   * Set once a Manual Scrape (a picked discovery result, a pasted
   * magnet/hash, or a pasted NZB URL) resolves this item. Opts it out of
   * `get_pending_items_for_retry`'s automatic re-scrape loop, since the
   * user has already made the pick that loop exists to make on its own.
   */
  manualScrapeOnly: Scalars['Boolean']['output'];
  /** Total number of media entries under this item. */
  mediaEntryCount: Scalars['Int']['output'];
  network?: Maybe<Scalars['String']['output']>;
  networkTimezone?: Maybe<Scalars['String']['output']>;
  parentId?: Maybe<Scalars['Int']['output']>;
  /**
   * Aggregated pin state across this item's media entries:
   * `"unpinned"` | `"pinning"` | `"partial"` | `"pinned"`.
   */
  pinState: Scalars['String']['output'];
  /** Total bytes pinned (or currently downloading) under this item. */
  pinnedBytes: Scalars['Int']['output'];
  /** Number of finalized pinned media entries under this item. */
  pinnedCount: Scalars['Int']['output'];
  /**
   * Absolute artwork URL. The column holds a bare path for anything indexed
   * before the plugins normalised what they wrote, so it is resolved here
   * rather than in each client.
   */
  posterPath?: Maybe<Scalars['String']['output']>;
  rating?: Maybe<Scalars['Float']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  scrapedAt?: Maybe<Scalars['DateTime']['output']>;
  scrapedTimes: Scalars['Int']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  showId?: Maybe<Scalars['Int']['output']>;
  /**
   * Absolute artwork URL for the parent show, resolved the same way as the
   * row's own poster.
   */
  showPosterPath?: Maybe<Scalars['String']['output']>;
  showStatus?: Maybe<ShowStatus>;
  showTitle?: Maybe<Scalars['String']['output']>;
  showTmdbId?: Maybe<Scalars['String']['output']>;
  showTvdbId?: Maybe<Scalars['String']['output']>;
  /**
   * Comma-separated distinct downloader/provider labels across this item's
   * downloaded media entries (e.g. `"alldebrid"`, `"usenet"`, or `"alldebrid, usenet"`).
   */
  sourceProviders?: Maybe<Scalars['String']['output']>;
  state: MediaItemState;
  /** Movies only: the earliest Digital/Physical release date TMDB lists. */
  streamingAt?: Maybe<Scalars['NaiveDate']['output']>;
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

export type MediaItemState =
  | 'Completed'
  | 'Failed'
  | 'Indexed'
  | 'Ongoing'
  | 'PartiallyCompleted'
  | 'Paused'
  | 'Scraped'
  | 'Unreleased';

/** Lightweight media state tree used for live state subscriptions. */
export type MediaItemStateTree = {
  /**
   * Mirrors `MediaItem.addedBy` — see
   * [`riven_core::entities::item_requests::resolve_added_by`] for the
   * full rules. Kept in sync with the full item view so this page's live
   * state updates (which use this lightweight type, not `MediaItemFull`)
   * don't silently drop the field once a subscription push overwrites the
   * initial full fetch.
   */
  addedBy?: Maybe<Scalars['String']['output']>;
  expectedFileCount: Scalars['Int']['output'];
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  seasons: Array<SeasonState>;
  state: MediaItemState;
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
};

/**
 * Minimal per-item library status: just enough to render a "Request" vs
 * "current state" button on a suggested-content card without paying for a
 * full season/episode tree (unlike `MediaItemStateTree`, which
 * `apply_indexed_media_item`-style callers need for shows but a poster card
 * never does). Returned in bulk by the `mediaItemStatusesBy*Ids` batch
 * queries so a whole carousel row resolves in one round trip instead of one
 * query per card.
 */
export type MediaItemStatus = {
  id: Scalars['Int']['output'];
  state: MediaItemState;
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
};

export type MediaItemType =
  | 'EPISODE'
  | 'MOVIE'
  | 'SEASON'
  | 'SHOW';

/**
 * The `media_metadata` document, derived from a release filename by
 * `riven_rank::derive_media_metadata` and stored as JSON on the entry.
 *
 * It is typed here rather than handed over as a `JSON` scalar because both
 * clients used to re-parse the blob — the Swift app in `FileDetailsView` and
 * the web frontend in `lib/types/riven.ts` — each maintaining its own copy of
 * a shape only this repo defines.
 */
export type MediaMetadata = {
  audioTracks: Array<AudioTrack>;
  bitrate?: Maybe<Scalars['Int']['output']>;
  containerFormat: Array<Scalars['String']['output']>;
  /** `parsed` when derived from the filename; set by whoever wrote the row. */
  dataSource?: Maybe<Scalars['String']['output']>;
  duration?: Maybe<Scalars['Float']['output']>;
  filename?: Maybe<Scalars['String']['output']>;
  isProper: Scalars['Boolean']['output'];
  isRemux: Scalars['Boolean']['output'];
  isRepack: Scalars['Boolean']['output'];
  originalFilename?: Maybe<Scalars['String']['output']>;
  parsedTitle?: Maybe<Scalars['String']['output']>;
  qualitySource?: Maybe<Scalars['String']['output']>;
  subtitleTracks: Array<SubtitleTrack>;
  video?: Maybe<VideoMetadata>;
  year?: Maybe<Scalars['Int']['output']>;
};

/** The franchise a movie belongs to, when TMDB says it belongs to one. */
export type MovieCollection = {
  backdropPath?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  name: Scalars['String']['output'];
  posterPath?: Maybe<Scalars['String']['output']>;
};

/** Input for requesting a movie to be tracked. */
export type MovieRequestInput = {
  /** External request ID for correlation with the originating content service. */
  externalRequestId?: InputMaybe<Scalars['String']['input']>;
  imdbId?: InputMaybe<Scalars['String']['input']>;
  /** Identifier of the external system (e.g. Seerr) that originated this request. */
  requestedBy?: InputMaybe<Scalars['String']['input']>;
  /** Title used as a placeholder until indexing fills in the canonical name. */
  title: Scalars['String']['input'];
  tmdbId?: InputMaybe<Scalars['String']['input']>;
};

export type MutationRoot = {
  /**
   * Reject a downloaded file: permanently blacklist the release behind it
   * and remove its tracked entry, then clear the owning item's retry
   * backoff so a replacement is searched for on the next scheduler pass.
   * Use when a download turned out wrong — mismatched title, bad quality,
   * wrong language, etc.
   */
  blacklistFilesystemEntry: Scalars['Boolean']['output'];
  /**
   * Force-check the live health of all media files attached to an item (or
   * its child episodes for a season/show): runs NNTP availability + video
   * header probes for Usenet files, and HTTP range + StremThru refresh checks
   * for Debrid files.
   */
  checkItemHealth: ItemHealthReport;
  /** Mark the instance-wide first-run setup flow as completed. */
  completeInitialSetup: Scalars['Boolean']['output'];
  /** Delete a custom ranking profile by ID. Built-in profiles cannot be deleted. */
  deleteCustomProfile: Scalars['Boolean']['output'];
  /**
   * Delete a specific filesystem entry (a single downloaded version) by its ID.
   * Returns true if the entry was found and deleted. The DB trigger on
   * `filesystem_entries` recomputes the owning item's state automatically.
   */
  deleteFilesystemEntry: Scalars['Boolean']['output'];
  /** Discover stream candidates without creating or mutating media items. */
  discoverStreams: Array<DiscoveredStream>;
  /**
   * Create or prepare the real target item only after the user picks a specific stream.
   *
   * For TV, the stream is matched against its parsed seasons (or the
   * caller-supplied `seasons` / `season_number`). A single-season pack links
   * to that season; a multi-season pack links to the **show** so the download
   * flow can fill every season it contains.
   */
  downloadDiscoveredStream: Scalars['String']['output'];
  /**
   * Manually queue a specific NZB by URL, bypassing indexer search entirely
   * — the usenet equivalent of [`download_discovered_stream`]'s explicit
   * magnet/hash field. The URL is hashed into the same `nzb-`-prefixed
   * `info_hash` a real newznab scrape would produce and stashed in Redis
   * under the same keys ([`nzb_url_redis_key`]), so `plugin-usenet`'s
   * download-time fetch can't tell the difference from a scraped result.
   *
   * TV has no parsed release metadata to infer seasons from here (there was
   * no scrape), so the caller must supply `season_number`/`episode_number`
   * or `seasons` explicitly.
   */
  downloadExplicitNzb: Scalars['String']['output'];
  /**
   * Change the configured pinned-storage directory while explicitly moving or deleting
   * existing pinned files (Admin only).
   */
  migratePinDir: PinDirMigrationResult;
  /** Pause items. */
  pauseItems: Scalars['Int']['output'];
  /** Queue specific media `filesystem_entries` rows to be pinned to local disk (Admin only). */
  pinFilesystemEntries: PinActionResult;
  /**
   * Pin all completed media entries belonging to the given movies, shows, seasons, or episodes,
   * optionally filtered to a specific `rankingProfile` (Admin only).
   */
  pinMediaItems: PinActionResult;
  /**
   * Turns a manually-pasted magnet link/hash into a full [`DiscoveredStream`]
   * card — same shape, same badges as a real scrape result — instead of
   * downloading it sight-unseen. Parses whatever the magnet's own `dn=`
   * carries through [`riven_rank::parse`] (the exact parser real scrape
   * results go through) for resolution/quality/audio/etc., and checks
   * debrid cache status via the same dispatch [`discover_streams`] uses.
   * Creates or mutates nothing — the pick only becomes real when the
   * resulting card's "Download This" calls `downloadDiscoveredStream`,
   * same as any other result in the list.
   */
  previewManualMagnet: DiscoveredStream;
  /**
   * The NZB equivalent of [`preview_manual_magnet`]: fetches the URL
   * (whether pasted directly or handed back by the upload endpoint),
   * peeks its release title the same way `plugin-usenet` does at ingest
   * time, and parses that through [`riven_rank::parse`]. Usenet has no
   * debrid-style cache concept — every `nzb-` hash is unconditionally
   * "cached" here, matching `plugin-usenet`'s own cache-check response.
   * Nothing is persisted; the fetched content is discarded once peeked.
   */
  previewManualNzb: DiscoveredStream;
  /**
   * Fetch a show's or movie's metadata again now, including its seasons and
   * episodes, instead of waiting for the next scheduled refresh. Returns
   * `false` if there is no such item.
   */
  refreshMetadata: Scalars['Boolean']['output'];
  /**
   * Re-acquire a usenet title whose release is broken (missing data) or was
   * never ingested. The item is "completed" only because it still has a
   * media filesystem entry, so reset alone bounces back to completed; we
   * delete that entry to genuinely un-complete it, then re-process. The
   * re-scrape's ingest availability probe skips any incomplete release, so a
   * complete one is picked.
   */
  regrabUsenetTitle: Scalars['String']['output'];
  /**
   * Take releases off the blacklist so they can be picked again. Each entry is
   * an item/release pair from `blacklistedStreams`. With `retry` (the default)
   * the affected items also get their retry backoff cleared, so the next
   * scheduler pass looks for them straight away instead of waiting out a
   * cooldown. Returns how many entries were removed.
   */
  removeBlacklistedStreams: Scalars['Int']['output'];
  /**
   * Take every blacklist entry matching a filter off the blacklist in one go —
   * the "select all N" behind the Blacklist page, which can span thousands of
   * entries. The filter is the one `blacklistedStreams` takes and matches the
   * same rows; leave every argument empty to clear the whole blacklist. `streamIds`
   * limits it to those releases (an empty list removes nothing).
   * `retry` works as for `removeBlacklistedStreams`. Returns how many entries
   * were removed.
   */
  removeBlacklistedStreamsMatching: Scalars['Int']['output'];
  /** Remove items by ID. */
  removeItems: Scalars['Int']['output'];
  /**
   * Re-order active and queued pin items; promoting an item above the active
   * limit cleanly pauses/flushes the preempted download and resumes it later (Admin only).
   */
  reorderPinQueue: PinActionResult;
  /**
   * Bulk-request movies and shows in a single call.
   *
   * Items are deduplicated by their primary external ID (TMDB for movies,
   * TVDB for shows, with IMDB as fallback) so duplicate entries from a
   * single content-service payload are collapsed before processing.
   *
   * Returns the count of unique items processed and separate lists of newly
   * created vs updated item requests. Conflicts (already-requested items
   * with no change) are silently skipped.
   */
  requestItems: RequestItemsResult;
  /**
   * Request a movie to be tracked and indexed.
   *
   * Returns a structured response. If an identical request already exists
   * the mutation succeeds without error but the `statusText` is `CONFLICT`
   * and `item` is `null`.
   */
  requestMovie: RequestItemMutationResponse;
  /**
   * Request a show (and optionally specific seasons) to be tracked and indexed.
   *
   * If the show was already requested but new seasons are included the request
   * is updated and `statusText` is `OK`. If nothing has changed `statusText`
   * is `CONFLICT` and `item` is `null`.
   */
  requestShow: RequestItemMutationResponse;
  /**
   * Re-run the availability scan for one usenet file now and persist the
   * result. Returns the new status (`healthy` / `unhealthy` / `not_media` /
   * `not_ingested` / `unknown`).
   */
  rescanUsenetHealth: Scalars['String']['output'];
  /** Reset items to Indexed state and clear failed_attempts. */
  resetItems: Scalars['Int']['output'];
  resetLibrary: Scalars['Int']['output'];
  /** Clear failed_attempts for items so they will be retried. */
  retryItems: Scalars['Int']['output'];
  /**
   * Save a custom profile. If `id` is provided the existing profile is
   * updated; otherwise a new one is created. Built-in profiles cannot be
   * modified through this mutation — use `setProfileEnabled` instead.
   */
  saveCustomProfile: Scalars['JSON']['output'];
  /**
   * Accepts Seerr's webhook payload (wrapped in a GraphQL envelope by the
   * JSON payload template `validate_webhook_settings` configures on Seerr)
   * and either acknowledges a `TEST_NOTIFICATION` ping or upserts the
   * requested movie/show directly into the library, mirroring what the
   * periodic content-service flow would have produced for the same
   * request — so users don't have to wait for the next poll cycle.
   */
  seerrHandleWebhook: Scalars['Boolean']['output'];
  /**
   * Send a notification built from placeholder data, so a custom
   * notification template can be previewed without waiting for a real
   * download. `itemType: MOVIE` previews the movie template; anything
   * else previews the show template as a single test episode.
   */
  sendTestNotification: Scalars['Boolean']['output'];
  /** Update the maximum number of simultaneous pin downloads (1–8) on the fly (Admin only). */
  setPinConcurrency: PinConcurrencyResult;
  /**
   * Enable or disable a ranking profile (built-in or custom) by name.
   * Enabled profiles are used for multi-version scraping and downloading.
   */
  setProfileEnabled: Scalars['Boolean']['output'];
  /**
   * Set the resolution a profile wants its files to reach (`720p`, `1080p` or
   * `2160p`), or `null` to turn upgrades off for it. Recently released items
   * whose file for the profile is below it are searched again for a better
   * release. Returns whether the profile exists.
   */
  setUpgradeCutoff: Scalars['Boolean']['output'];
  /** Unpause items (derives next state from current facts). */
  unpauseItems: Scalars['Int']['output'];
  /** Cancel/unpin specific media `filesystem_entries` rows and remove local copies (Admin only). */
  unpinFilesystemEntries: PinActionResult;
  /** Unpin all media entries belonging to the given movies, shows, seasons, or episodes (Admin only). */
  unpinMediaItems: PinActionResult;
  /** Save the Global / Default ranking settings used when no profile is enabled. */
  updateDefaultRankSettings: Scalars['Boolean']['output'];
  /**
   * Update settings for any profile (built-in or custom) by name.
   * For built-in profiles these are stored as overrides that get merged on
   * top of the Rust defaults at load time.
   */
  updateProfileSettings: Scalars['Boolean']['output'];
  /**
   * The single write entry point for settings: the "general" section or any
   * plugin (by name). Persists the section's values, reconciles its side
   * effects (general → logging/downloader/VFS; plugin → revalidate), and
   * returns the updated section so the UI gets fresh enabled/valid state.
   */
  updateSettings: SettingsSection;
};


export type MutationRootBlacklistFilesystemEntryArgs = {
  id: Scalars['Int']['input'];
};


export type MutationRootCheckItemHealthArgs = {
  mediaItemId: Scalars['Int']['input'];
};


export type MutationRootDeleteCustomProfileArgs = {
  id: Scalars['Int']['input'];
};


export type MutationRootDeleteFilesystemEntryArgs = {
  id: Scalars['Int']['input'];
};


export type MutationRootDiscoverStreamsArgs = {
  cachedOnly?: InputMaybe<Scalars['Boolean']['input']>;
  episodeNumber?: InputMaybe<Scalars['Int']['input']>;
  imdbId?: InputMaybe<Scalars['String']['input']>;
  itemType: MediaItemType;
  seasons?: InputMaybe<Array<Scalars['Int']['input']>>;
  title: Scalars['String']['input'];
  tmdbId?: InputMaybe<Scalars['String']['input']>;
  tvdbId?: InputMaybe<Scalars['String']['input']>;
};


export type MutationRootDownloadDiscoveredStreamArgs = {
  episodeNumber?: InputMaybe<Scalars['Int']['input']>;
  imdbId?: InputMaybe<Scalars['String']['input']>;
  infoHash: Scalars['String']['input'];
  itemType: MediaItemType;
  magnet: Scalars['String']['input'];
  parsedData?: InputMaybe<Scalars['JSON']['input']>;
  profileName?: InputMaybe<Scalars['String']['input']>;
  rank?: InputMaybe<Scalars['Int']['input']>;
  seasonNumber?: InputMaybe<Scalars['Int']['input']>;
  seasons?: InputMaybe<Array<Scalars['Int']['input']>>;
  title: Scalars['String']['input'];
  tmdbId?: InputMaybe<Scalars['String']['input']>;
  tvdbId?: InputMaybe<Scalars['String']['input']>;
};


export type MutationRootDownloadExplicitNzbArgs = {
  episodeNumber?: InputMaybe<Scalars['Int']['input']>;
  imdbId?: InputMaybe<Scalars['String']['input']>;
  itemType: MediaItemType;
  nzbUrl: Scalars['String']['input'];
  seasonNumber?: InputMaybe<Scalars['Int']['input']>;
  seasons?: InputMaybe<Array<Scalars['Int']['input']>>;
  title: Scalars['String']['input'];
  tmdbId?: InputMaybe<Scalars['String']['input']>;
  tvdbId?: InputMaybe<Scalars['String']['input']>;
};


export type MutationRootMigratePinDirArgs = {
  action: PinDirMigrationAction;
  newDir: Scalars['String']['input'];
};


export type MutationRootPauseItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
};


export type MutationRootPinFilesystemEntriesArgs = {
  entryIds: Array<Scalars['Int']['input']>;
};


export type MutationRootPinMediaItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
  rankingProfile?: InputMaybe<Scalars['String']['input']>;
};


export type MutationRootPreviewManualMagnetArgs = {
  episodeNumber?: InputMaybe<Scalars['Int']['input']>;
  infoHash: Scalars['String']['input'];
  itemType: MediaItemType;
  magnet: Scalars['String']['input'];
  seasonNumber?: InputMaybe<Scalars['Int']['input']>;
};


export type MutationRootPreviewManualNzbArgs = {
  episodeNumber?: InputMaybe<Scalars['Int']['input']>;
  itemType: MediaItemType;
  nzbUrl: Scalars['String']['input'];
  seasonNumber?: InputMaybe<Scalars['Int']['input']>;
};


export type MutationRootRefreshMetadataArgs = {
  mediaItemId: Scalars['Int']['input'];
};


export type MutationRootRegrabUsenetTitleArgs = {
  mediaItemId: Scalars['Int']['input'];
};


export type MutationRootRemoveBlacklistedStreamsArgs = {
  entries: Array<BlacklistedStreamKey>;
  retry?: Scalars['Boolean']['input'];
};


export type MutationRootRemoveBlacklistedStreamsMatchingArgs = {
  mediaItemId?: InputMaybe<Scalars['Int']['input']>;
  permanent?: InputMaybe<Scalars['Boolean']['input']>;
  retry?: Scalars['Boolean']['input'];
  search?: InputMaybe<Scalars['String']['input']>;
  source?: InputMaybe<StreamSource>;
  streamIds?: InputMaybe<Array<Scalars['Int']['input']>>;
};


export type MutationRootRemoveItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
};


export type MutationRootReorderPinQueueArgs = {
  entryIds: Array<Scalars['Int']['input']>;
};


export type MutationRootRequestItemsArgs = {
  movies: Array<MovieRequestInput>;
  shows: Array<ShowRequestInput>;
};


export type MutationRootRequestMovieArgs = {
  input: MovieRequestInput;
};


export type MutationRootRequestShowArgs = {
  input: ShowRequestInput;
};


export type MutationRootRescanUsenetHealthArgs = {
  fileIndex: Scalars['Int']['input'];
  infoHash: Scalars['String']['input'];
};


export type MutationRootResetItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
};


export type MutationRootRetryItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
};


export type MutationRootSaveCustomProfileArgs = {
  enabled?: InputMaybe<Scalars['Boolean']['input']>;
  id?: InputMaybe<Scalars['Int']['input']>;
  name: Scalars['String']['input'];
  settings: Scalars['JSON']['input'];
};


export type MutationRootSeerrHandleWebhookArgs = {
  payload: Scalars['JSON']['input'];
};


export type MutationRootSendTestNotificationArgs = {
  itemType: MediaItemType;
};


export type MutationRootSetPinConcurrencyArgs = {
  maxConcurrentItems: Scalars['Int']['input'];
};


export type MutationRootSetProfileEnabledArgs = {
  enabled: Scalars['Boolean']['input'];
  name: Scalars['String']['input'];
};


export type MutationRootSetUpgradeCutoffArgs = {
  cutoff?: InputMaybe<Scalars['String']['input']>;
  profileName: Scalars['String']['input'];
};


export type MutationRootUnpauseItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
};


export type MutationRootUnpinFilesystemEntriesArgs = {
  entryIds: Array<Scalars['Int']['input']>;
};


export type MutationRootUnpinMediaItemsArgs = {
  ids: Array<Scalars['Int']['input']>;
};


export type MutationRootUpdateDefaultRankSettingsArgs = {
  settings: Scalars['JSON']['input'];
};


export type MutationRootUpdateProfileSettingsArgs = {
  name: Scalars['String']['input'];
  settings: Scalars['JSON']['input'];
};


export type MutationRootUpdateSettingsArgs = {
  section: Scalars['String']['input'];
  values: Scalars['JSON']['input'];
};

/** Shared status enum returned by all structured mutation responses. */
export type MutationStatusText =
  | 'BAD_REQUEST'
  | 'CONFLICT'
  | 'CREATED'
  | 'INTERNAL_SERVER_ERROR'
  | 'NOT_FOUND'
  | 'OK';

export type NeedsAttention = {
  items: Array<StuckItem>;
  /** Every wanted, released item with no file that is failed or stuck. */
  total: Scalars['Int']['output'];
};

/** Live health of one configured NNTP provider. */
export type NntpProviderHealth = {
  /** Open sockets currently servicing a fetch. */
  activeConnections: Scalars['Int']['output'];
  /** Consecutive "no such article" answers since the last success. */
  consecutiveNotFound: Scalars['Int']['output'];
  /**
   * Provider is being tried after healthier ones because it keeps
   * answering 430 for articles others can serve.
   */
  demoted: Scalars['Boolean']['output'];
  host: Scalars['String']['output'];
  /** Open sockets sitting idle in the pool. */
  idleConnections: Scalars['Int']['output'];
  isBackup: Scalars['Boolean']['output'];
  /** Connection ceiling (`max_connections`). */
  maxConnections: Scalars['Int']['output'];
  /** Open sockets right now (idle + in-flight). */
  openConnections: Scalars['Int']['output'];
  port: Scalars['Int']['output'];
  /** Lower = preferred. Primaries are tried before backups. */
  priority: Scalars['Int']['output'];
};

export type PersonCredit = {
  backdropPath?: Maybe<Scalars['String']['output']>;
  character?: Maybe<Scalars['String']['output']>;
  department?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  indexer: Scalars['String']['output'];
  job?: Maybe<Scalars['String']['output']>;
  mediaType: Scalars['String']['output'];
  originalTitle: Scalars['String']['output'];
  popularity?: Maybe<Scalars['Float']['output']>;
  posterPath?: Maybe<Scalars['String']['output']>;
  releaseDate?: Maybe<Scalars['String']['output']>;
  title: Scalars['String']['output'];
  voteAverage?: Maybe<Scalars['Float']['output']>;
  voteCount?: Maybe<Scalars['Int']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

export type PersonDetails = {
  alsoKnownAs: Array<Scalars['String']['output']>;
  biography?: Maybe<Scalars['String']['output']>;
  birthday?: Maybe<Scalars['String']['output']>;
  castCredits: Array<PersonCredit>;
  crewCredits: Array<PersonCredit>;
  deathday?: Maybe<Scalars['String']['output']>;
  externalIds: Array<ExternalId>;
  gender?: Maybe<Scalars['String']['output']>;
  homepage?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  indexer: Scalars['String']['output'];
  knownForDepartment?: Maybe<Scalars['String']['output']>;
  name: Scalars['String']['output'];
  placeOfBirth?: Maybe<Scalars['String']['output']>;
  profilePath?: Maybe<Scalars['String']['output']>;
  /**
   * Surfaced beside `externalIds` so the UI can link to TMDB without
   * searching the list for it.
   */
  tmdbId?: Maybe<Scalars['Int']['output']>;
  tvdbUrl?: Maybe<Scalars['String']['output']>;
};

export type PinActionResult = {
  affectedCount: Scalars['Int']['output'];
  entryIds: Array<Scalars['Int']['output']>;
};

export type PinConcurrencyResult = {
  maxConcurrentItems: Scalars['Int']['output'];
};

export type PinDirDiskSpace = {
  diskFreeBytes: Scalars['Int']['output'];
  diskTotalBytes: Scalars['Int']['output'];
  path: Scalars['String']['output'];
};

export type PinDirMigrationAction =
  /** Cancel in-flight pins, delete local copies, reset entries to virtual streaming, and switch path. */
  | 'DELETE_AND_UNPIN'
  /** Move existing pinned files to the new path (rename or cross-disk copy + verify). */
  | 'MOVE';

export type PinDirMigrationResult = {
  movedCount: Scalars['Int']['output'];
  newDir: Scalars['String']['output'];
  removedCount: Scalars['Int']['output'];
};

export type PinQueueItem = {
  entryId: Scalars['Int']['output'];
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  fileSize: Scalars['Int']['output'];
  itemType: Scalars['String']['output'];
  mediaItemId: Scalars['Int']['output'];
  pinError?: Maybe<Scalars['String']['output']>;
  pinPriority: Scalars['Int']['output'];
  pinState: Scalars['String']['output'];
  pinnedBytes: Scalars['Int']['output'];
  provider?: Maybe<Scalars['String']['output']>;
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  showTitle?: Maybe<Scalars['String']['output']>;
  title: Scalars['String']['output'];
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
};

export type PinnedStorageSummary = {
  diskFreeBytes: Scalars['Int']['output'];
  diskTotalBytes: Scalars['Int']['output'];
  fileCount: Scalars['Int']['output'];
  maxConcurrentItems: Scalars['Int']['output'];
  maxPinBytes: Scalars['Int']['output'];
  minFreeBytes: Scalars['Int']['output'];
  parallelChunks: Scalars['Int']['output'];
  pinDir: Scalars['String']['output'];
  pinnedBytes: Scalars['Int']['output'];
};

export type PlaybackMethod =
  | 'DIRECT_PLAY'
  | 'DIRECT_STREAM'
  | 'TRANSCODE'
  | 'UNKNOWN';

export type PlaybackState =
  | 'BUFFERING'
  | 'IDLE'
  | 'PAUSED'
  | 'PLAYING'
  | 'UNKNOWN';

export type ProductionCompany = {
  id: Scalars['Int']['output'];
  logoPath?: Maybe<Scalars['String']['output']>;
  name: Scalars['String']['output'];
  originCountry?: Maybe<Scalars['String']['output']>;
};

export type ProviderBreakdown = {
  count: Scalars['Int']['output'];
  provider: Scalars['String']['output'];
};

export type QualityInsights = {
  /** One entry per profile that has an upgrade cutoff. */
  belowCutoff: Array<BelowCutoff>;
  hdr: Array<LabelTotal>;
  resolutions: Array<LabelTotal>;
  sources: Array<LabelTotal>;
};

export type QueryRoot = {
  /** Get active playback sessions from configured media-server plugins. */
  activePlaybackSessions: Array<ActivePlaybackSession>;
  /**
   * Get completed-item activity counts grouped by date (past year).
   * Returns a JSON object mapping ISO date strings (YYYY-MM-DD) to counts.
   */
  activity: Scalars['JSON']['output'];
  /**
   * Library history, newest first. `kinds` limits to those events (none = all);
   * `search` matches the title, the detail text or an `S01E02` tag;
   * `mediaItemId` limits to one item and everything beneath it.
   */
  activityEvents: ActivityPage;
  /**
   * The blacklist grouped by release: one row per release, however many items
   * it is blacklisted for (a season pack for nine episodes is one row). Takes
   * the same filters as `blacklistedStreams`, which lists a release's
   * individual entries (pass its `streamId` in `streamIds`).
   */
  blacklistedReleases: BlacklistedReleasePage;
  /**
   * One page of blacklist entries, permanent ones first. `search` matches the
   * item title, the release name, the reason or the info hash; `permanent`
   * narrows to permanent (`true`) or temporary (`false`) entries; `source`
   * to usenet or torrent releases; `mediaItemId` to one item and everything
   * beneath it (a show includes its seasons and episodes).
   */
  blacklistedStreams: BlacklistedStreamPage;
  /**
   * Calendar feed, with show title resolved in a single query: upcoming
   * unreleased items (and movies awaiting streaming, at most `limit`,
   * default 100), plus every movie and episode that aired or streamed in the
   * last `historyDays` days (default 0, capped at a year) whatever its
   * state, so a release that never downloaded is still on the calendar.
   */
  calendar: Array<CalendarEntry>;
  companyDetails: PersonDetails;
  /** Return all ranking profiles (built-in + custom) with their enabled status. */
  customProfiles: Scalars['JSON']['output'];
  /** Get debrid account information for all configured stores. */
  debridAccountInfo: Array<DebridUserInfo>;
  defaultRankProfile: Scalars['JSON']['output'];
  /** Diagnosis of why an item hasn't downloaded. `null` if there is no such item. */
  diagnosis?: Maybe<Diagnosis>;
  /** Global / Default ranking settings used when no profile is enabled. */
  globalRankSettings: Scalars['JSON']['output'];
  /**
   * Query and grab totals per indexer, busiest first. Counters are flushed
   * from memory once a minute, so the newest activity can lag by that much.
   */
  indexerStats: Array<IndexerStats>;
  /**
   * Return instance-level status flags used by frontend bootstrap flows.
   * Owns the setup-readiness rule so the UI never has to recompute it.
   */
  instanceStatus: InstanceStatus;
  /**
   * The id of every item `items` would list across all its pages for the same
   * `types` / `search` / `states` — what the library's "select all N matching"
   * feeds to the bulk reset, retry, pause and remove mutations. At most 50,000
   * (`repo::MAX_ITEM_IDS`); compare its length with `items.totalItems` to see
   * whether it was cut short.
   */
  itemIds: Array<Scalars['Int']['output']>;
  /**
   * `sort` is one of `date_desc` (default), `date_asc`, `title_asc`,
   * `title_desc`, `released_desc`, `released_asc`, `size_desc`,
   * `size_asc`, or `downloaded_desc` — the last orders by each item's
   * newest download and leaves out items with nothing downloaded.
   */
  items: ItemsPage;
  /** Everything the dashboard's insight panels show, in one round trip. */
  libraryInsights: LibraryInsights;
  logs: Array<LogEntry>;
  mediaItemFullByTmdb?: Maybe<MediaItemFull>;
  mediaItemFullByTvdb?: Maybe<MediaItemFull>;
  mediaItemStateByTmdb?: Maybe<MediaItemStateTree>;
  mediaItemStateByTvdb?: Maybe<MediaItemStateTree>;
  /**
   * Bulk library-status lookup for a set of TMDB ids: one round trip for
   * a whole suggested-content carousel row instead of one query per card.
   * Ids not found in the library are simply absent from the result — the
   * caller treats "no matching entry" as "not yet requested".
   */
  mediaItemStatusesByTmdbIds: Array<MediaItemStatus>;
  /**
   * Bulk library-status lookup for a set of TVDB ids — the show-side
   * counterpart to `mediaItemStatusesByTmdbIds`, same batching rationale.
   */
  mediaItemStatusesByTvdbIds: Array<MediaItemStatus>;
  /**
   * The media server's own page for a completed item, for a "Play Now"
   * button — resolved live, on demand, rather than stored: nothing in
   * riven tracks a media server's internal item id today, and doing that
   * lookup only on the rare click a card actually gets (instead of for
   * every card a carousel renders) keeps this off the hot path entirely.
   * `None` if no configured media-server plugin could find a match.
   */
  mediaServerDeepLink?: Maybe<Scalars['String']['output']>;
  /**
   * Configured, valid media-server plugins able to answer `mediaServerDeepLink`
   * (e.g. `["plex"]`, `["jellyfin"]`, `["emby"]`). Empty when none is configured.
   */
  mediaServerProviders: Array<Scalars['String']['output']>;
  /**
   * Everything the movie detail page renders, in one shape shared with
   * `showDetails`.
   */
  movieDetails: MediaDetails;
  /**
   * Per-provider NNTP health (connections + demotion state). Empty when
   * usenet isn't configured.
   */
  nntpProviders: Array<NntpProviderHealth>;
  /** A cast/crew member or a company, both rendered through one shape. */
  personDetails: PersonDetails;
  /** Inspect `statvfs` disk capacity for a candidate pin directory before saving (Admin only). */
  pinDirDiskSpace: PinDirDiskSpace;
  /** List active (`pinning`), waiting (`queued`), and `failed` pin downloads (Admin only). */
  pinQueue: Array<PinQueueItem>;
  /** Live storage budget and disk-capacity breakdown for pinned media (Admin only). */
  pinnedStorageSummary: PinnedStorageSummary;
  /**
   * Count of completed downloads grouped by where they came from: `usenet`,
   * or the debrid store that served them (`realdebrid`, `alldebrid`, …).
   */
  providerBreakdown: Array<ProviderBreakdown>;
  /**
   * Return all quality profiles as an ordered array of
   * `{ id, label, description, settings }` objects.
   * The `settings` field reflects the *effective* settings (base preset merged
   * with any user overrides stored in the database), so the UI always shows
   * the values that will actually be used at runtime.
   */
  qualityProfiles: Scalars['JSON']['output'];
  /** A single job by id, wherever it currently sits. */
  queueJob?: Maybe<QueueJob>;
  /**
   * One page of a queue's jobs in a given state: newest first for done and
   * dead, next-to-run first for scheduled, queue order for the rest.
   */
  queueJobs: QueueJobPage;
  /**
   * Jobs that completed or failed across every queue, bucketed over a
   * window. Counted from when this version started recording.
   */
  queueThroughput: QueueThroughput;
  /** Every queue with its job counts. */
  queues: Array<QueueSummary>;
  rankSettingsSchema: Scalars['JSON']['output'];
  ratings: RatingsResponse;
  resolveExternalId: IdResolution;
  searchTmdb: TmdbPage;
  /**
   * Every configurable settings surface — the instance-wide "general"
   * section plus one section per plugin — each with the schema to render it
   * and its typed values. This is the single read the settings/setup UIs use.
   */
  settingsSections: Array<SettingsSection>;
  /**
   * Ordered setup sections that plugins are grouped under (by `PluginInfo.category`).
   * This is the single source of truth for setup-step grouping, labels, and order.
   */
  setupGroups: Array<SetupGroup>;
  /**
   * Everything the show detail page renders, in one shape shared with
   * `movieDetails`. `id` is a TVDB series id; `tmdbId` is only used to ask
   * Trakt for related titles when the page was reached from a TMDB id.
   */
  showDetails: MediaDetails;
  stats: LibraryStats;
  tmdbCategory: TmdbPage;
  tmdbCollectionDetails: TmdbCollectionDetails;
  tmdbLogoAndCert: TmdbLogoAndCert;
  traktRecommendations: Array<TmdbListItem>;
  trendingAnilist: AnilistPage;
  trendingTmdb: TmdbPage;
  /**
   * Each profile's upgrade cutoff, for the profiles that have one: the
   * resolution recently released items are upgraded towards.
   */
  upgradeCutoffs: Array<UpgradeCutoff>;
  /** Cache + fetch metrics for the in-process usenet streaming engine. */
  usenetStreamingHealth: UsenetStreamingHealth;
  /**
   * Per-title usenet health from the background availability scanner.
   * Ordered worst-first (unhealthy or not media, then most missing segments).
   */
  usenetTitleHealth: Array<UsenetTitleHealth>;
  /**
   * Title-health counts grouped by status. The `WHERE EXISTS` filter must
   * mirror `usenet_title_health` so the summary matches the listed rows.
   */
  usenetTitleHealthSummary: UsenetTitleHealthSummary;
  /**
   * Per-provider download traffic — lifetime totals + a daily series for
   * the usage-trend chart.
   */
  usenetTraffic: UsenetTraffic;
  viewer: Viewer;
  /** Count of movies and shows per release year. */
  yearReleases: Array<YearRelease>;
};


export type QueryRootActivityEventsArgs = {
  kinds?: InputMaybe<Array<ActivityKind>>;
  mediaItemId?: InputMaybe<Scalars['Int']['input']>;
  page?: Scalars['Int']['input'];
  pageSize?: InputMaybe<Scalars['Int']['input']>;
  search?: InputMaybe<Scalars['String']['input']>;
};


export type QueryRootBlacklistedReleasesArgs = {
  mediaItemId?: InputMaybe<Scalars['Int']['input']>;
  page?: Scalars['Int']['input'];
  pageSize?: InputMaybe<Scalars['Int']['input']>;
  permanent?: InputMaybe<Scalars['Boolean']['input']>;
  search?: InputMaybe<Scalars['String']['input']>;
  source?: InputMaybe<StreamSource>;
};


export type QueryRootBlacklistedStreamsArgs = {
  mediaItemId?: InputMaybe<Scalars['Int']['input']>;
  page?: Scalars['Int']['input'];
  pageSize?: InputMaybe<Scalars['Int']['input']>;
  permanent?: InputMaybe<Scalars['Boolean']['input']>;
  search?: InputMaybe<Scalars['String']['input']>;
  source?: InputMaybe<StreamSource>;
  streamIds?: InputMaybe<Array<Scalars['Int']['input']>>;
};


export type QueryRootCalendarArgs = {
  historyDays?: InputMaybe<Scalars['Int']['input']>;
  limit?: InputMaybe<Scalars['Int']['input']>;
};


export type QueryRootCompanyDetailsArgs = {
  id: Scalars['Int']['input'];
};


export type QueryRootDiagnosisArgs = {
  mediaItemId: Scalars['Int']['input'];
};


export type QueryRootItemIdsArgs = {
  pinFilter?: InputMaybe<Scalars['String']['input']>;
  search?: InputMaybe<Scalars['String']['input']>;
  states?: InputMaybe<Array<MediaItemState>>;
  types?: InputMaybe<Array<MediaItemType>>;
};


export type QueryRootItemsArgs = {
  limit?: InputMaybe<Scalars['Int']['input']>;
  page?: InputMaybe<Scalars['Int']['input']>;
  pinFilter?: InputMaybe<Scalars['String']['input']>;
  search?: InputMaybe<Scalars['String']['input']>;
  sort?: InputMaybe<Scalars['String']['input']>;
  states?: InputMaybe<Array<MediaItemState>>;
  types?: InputMaybe<Array<MediaItemType>>;
};


export type QueryRootLogsArgs = {
  level?: InputMaybe<Scalars['String']['input']>;
  limit?: InputMaybe<Scalars['Int']['input']>;
};


export type QueryRootMediaItemFullByTmdbArgs = {
  tmdbId: Scalars['String']['input'];
};


export type QueryRootMediaItemFullByTvdbArgs = {
  tvdbId: Scalars['String']['input'];
};


export type QueryRootMediaItemStateByTmdbArgs = {
  tmdbId: Scalars['String']['input'];
};


export type QueryRootMediaItemStateByTvdbArgs = {
  tvdbId: Scalars['String']['input'];
};


export type QueryRootMediaItemStatusesByTmdbIdsArgs = {
  tmdbIds: Array<Scalars['String']['input']>;
};


export type QueryRootMediaItemStatusesByTvdbIdsArgs = {
  tvdbIds: Array<Scalars['String']['input']>;
};


export type QueryRootMediaServerDeepLinkArgs = {
  mediaItemId: Scalars['Int']['input'];
};


export type QueryRootMovieDetailsArgs = {
  id: Scalars['Int']['input'];
};


export type QueryRootPersonDetailsArgs = {
  id: Scalars['Int']['input'];
  indexer?: InputMaybe<Scalars['String']['input']>;
};


export type QueryRootPinDirDiskSpaceArgs = {
  path: Scalars['String']['input'];
};


export type QueryRootPinQueueArgs = {
  limit?: InputMaybe<Scalars['Int']['input']>;
};


export type QueryRootQueueJobArgs = {
  id: Scalars['String']['input'];
  queue: Scalars['String']['input'];
};


export type QueryRootQueueJobsArgs = {
  page?: Scalars['Int']['input'];
  pageSize?: InputMaybe<Scalars['Int']['input']>;
  queue: Scalars['String']['input'];
  state: QueueJobState;
};


export type QueryRootQueueThroughputArgs = {
  window: ThroughputWindow;
};


export type QueryRootRatingsArgs = {
  id: Scalars['String']['input'];
  indexer: Scalars['String']['input'];
  mediaType?: InputMaybe<Scalars['String']['input']>;
};


export type QueryRootResolveExternalIdArgs = {
  from: Scalars['String']['input'];
  id: Scalars['String']['input'];
  mediaType?: InputMaybe<Scalars['String']['input']>;
  to: Scalars['String']['input'];
};


export type QueryRootSearchTmdbArgs = {
  params?: InputMaybe<Scalars['JSON']['input']>;
  searchMode?: InputMaybe<Scalars['String']['input']>;
  type: Scalars['String']['input'];
};


export type QueryRootShowDetailsArgs = {
  id: Scalars['Int']['input'];
  tmdbId?: InputMaybe<Scalars['String']['input']>;
};


export type QueryRootTmdbCategoryArgs = {
  category: Scalars['String']['input'];
  page?: InputMaybe<Scalars['Int']['input']>;
  type: Scalars['String']['input'];
};


export type QueryRootTmdbCollectionDetailsArgs = {
  id: Scalars['Int']['input'];
};


export type QueryRootTmdbLogoAndCertArgs = {
  id: Scalars['Int']['input'];
  type: Scalars['String']['input'];
};


export type QueryRootTraktRecommendationsArgs = {
  id: Scalars['String']['input'];
  idType: Scalars['String']['input'];
  mediaType: Scalars['String']['input'];
};


export type QueryRootTrendingAnilistArgs = {
  page?: InputMaybe<Scalars['Int']['input']>;
  perPage?: InputMaybe<Scalars['Int']['input']>;
};


export type QueryRootTrendingTmdbArgs = {
  page?: InputMaybe<Scalars['Int']['input']>;
  timeWindow: Scalars['String']['input'];
  type: Scalars['String']['input'];
};

/** One job in a queue. */
export type QueueJob = {
  /** How many times the job has run. */
  attempts?: Maybe<Scalars['Int']['output']>;
  /** Unix seconds it last finished (successfully or not). */
  doneAt?: Maybe<Scalars['Int']['output']>;
  id: Scalars['String']['output'];
  /** Unix seconds a worker claimed it. */
  lockedAt?: Maybe<Scalars['Int']['output']>;
  lockedBy?: Maybe<Scalars['String']['output']>;
  maxAttempts?: Maybe<Scalars['Int']['output']>;
  /** The job's arguments. */
  payload?: Maybe<Scalars['JSON']['output']>;
  queue: Scalars['String']['output'];
  /** The handler's result as apalis stored it (`{"Ok":null}` or an error). */
  result?: Maybe<Scalars['String']['output']>;
  /** Unix seconds a scheduled job becomes runnable. */
  runAt?: Maybe<Scalars['Int']['output']>;
  state: QueueJobState;
};

export type QueueJobPage = {
  jobs: Array<QueueJob>;
  /** Jobs in this state across all pages. */
  total: Scalars['Int']['output'];
};

/** Where a job is in its life, derived from which apalis structure holds it. */
export type QueueJobState =
  /** Failed for good (kept for a day). */
  | 'DEAD'
  /** Finished successfully (kept for a few hours). */
  | 'DONE'
  /** Ready to run; waiting for a free worker. */
  | 'PENDING'
  /** Claimed by a worker. */
  | 'RUNNING'
  /** Waiting for a later time: a retry's backoff, or a deliberate delay. */
  | 'SCHEDULED';

/** Job counts for one queue. */
export type QueueSummary = {
  dead: Scalars['Int']['output'];
  done: Scalars['Int']['output'];
  /** The apalis queue name, e.g. `riven:scrape`. */
  name: Scalars['String']['output'];
  pending: Scalars['Int']['output'];
  running: Scalars['Int']['output'];
  scheduled: Scalars['Int']['output'];
  /** Workers currently registered on the queue. */
  workers: Scalars['Int']['output'];
};

/** Jobs that finished across every queue over a window. */
export type QueueThroughput = {
  bucketSeconds: Scalars['Int']['output'];
  completed: Scalars['Int']['output'];
  /** Jobs that ran out of attempts. */
  failed: Scalars['Int']['output'];
  points: Array<ThroughputPoint>;
  /**
   * Unix seconds recording began. Earlier history does not exist, so a
   * window reaching back past this is partly empty.
   */
  recordingSince?: Maybe<Scalars['Int']['output']>;
};

export type RatingScore = {
  image?: Maybe<Scalars['String']['output']>;
  name: Scalars['String']['output'];
  score: Scalars['String']['output'];
  url?: Maybe<Scalars['String']['output']>;
};

export type RatingsResponse = {
  anilistId?: Maybe<Scalars['Int']['output']>;
  imdbId?: Maybe<Scalars['String']['output']>;
  mediaType?: Maybe<Scalars['String']['output']>;
  scores: Array<RatingScore>;
  tmdbId?: Maybe<Scalars['Int']['output']>;
};

/** Structured response returned by `requestMovie` and `requestShow`. */
export type RequestItemMutationResponse = {
  errorCode?: Maybe<RequestItemMutationResponseErrorCode>;
  /** The item request that was created or updated; `null` on conflict. */
  item?: Maybe<ItemRequest>;
  message: Scalars['String']['output'];
  statusText: MutationStatusText;
  success: Scalars['Boolean']['output'];
};

export type RequestItemMutationResponseErrorCode =
  | 'CONFLICT'
  | 'UNEXPECTED_ERROR';

/** Returned by `requestItems` — a summary of a bulk upsert operation. */
export type RequestItemsResult = {
  /** Total number of unique items processed after deduplication. */
  count: Scalars['Int']['output'];
  /** Newly created item requests. */
  newItems: Array<ItemRequest>;
  /** Item requests that were updated (e.g. new seasons added to an existing show request). */
  updatedItems: Array<ItemRequest>;
};

export type RivenNotification = {
  count?: Maybe<Scalars['Int']['output']>;
  durationSeconds?: Maybe<Scalars['Float']['output']>;
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  error?: Maybe<Scalars['String']['output']>;
  eventType: Scalars['String']['output'];
  fullTitle?: Maybe<Scalars['String']['output']>;
  id?: Maybe<Scalars['Int']['output']>;
  imdbId?: Maybe<Scalars['String']['output']>;
  itemType?: Maybe<Scalars['String']['output']>;
  newItems?: Maybe<Scalars['Int']['output']>;
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  /**
   * For an episode or season: the show it belongs to. Its own `title` is
   * only the episode or season name.
   */
  showTitle?: Maybe<Scalars['String']['output']>;
  streamCount?: Maybe<Scalars['Int']['output']>;
  title?: Maybe<Scalars['String']['output']>;
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

/** Where the last search's candidates went. */
export type ScrapeFunnel = {
  accepted: Scalars['Int']['output'];
  /** Releases returned, how many passed ranking for this item, how many were new. */
  candidates: Scalars['Int']['output'];
  newStreams: Scalars['Int']['output'];
  scrapedAt?: Maybe<Scalars['DateTime']['output']>;
  /** Scraper plugins asked, how many never answered, how many had results. */
  scrapersAsked: Scalars['Int']['output'];
  scrapersFailed: Scalars['Int']['output'];
  scrapersWithResults: Scalars['Int']['output'];
};

/** Season with its episodes and their file info. */
export type SeasonFull = {
  absoluteNumber?: Maybe<Scalars['Int']['output']>;
  activeStreamId?: Maybe<Scalars['Int']['output']>;
  /**
   * Who is responsible for this item existing, for display next to other
   * item metadata. See [`super::item_requests::resolve_added_by`] for the
   * full rules — `None` only for an item with no linked request at all
   * (e.g. `discoverItem`, which never creates one).
   */
  addedBy?: Maybe<Scalars['String']['output']>;
  airedAt?: Maybe<Scalars['NaiveDate']['output']>;
  airedAtUtc?: Maybe<Scalars['DateTime']['output']>;
  aliases?: Maybe<Scalars['JSON']['output']>;
  contentRating?: Maybe<ContentRating>;
  country?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  episodeNumber?: Maybe<Scalars['Int']['output']>;
  episodes: Array<EpisodeFull>;
  failedAttempts: Scalars['Int']['output'];
  fullTitle?: Maybe<Scalars['String']['output']>;
  genres?: Maybe<Scalars['JSON']['output']>;
  id: Scalars['Int']['output'];
  imdbId?: Maybe<Scalars['String']['output']>;
  indexedAt?: Maybe<Scalars['DateTime']['output']>;
  isAnime: Scalars['Boolean']['output'];
  isRequested: Scalars['Boolean']['output'];
  isSpecial?: Maybe<Scalars['Boolean']['output']>;
  itemRequestId?: Maybe<Scalars['Int']['output']>;
  itemType: MediaItemType;
  language?: Maybe<Scalars['String']['output']>;
  lastScrapeAttemptAt?: Maybe<Scalars['DateTime']['output']>;
  /**
   * Set once a Manual Scrape (a picked discovery result, a pasted
   * magnet/hash, or a pasted NZB URL) resolves this item. Opts it out of
   * `get_pending_items_for_retry`'s automatic re-scrape loop, since the
   * user has already made the pick that loop exists to make on its own.
   */
  manualScrapeOnly: Scalars['Boolean']['output'];
  network?: Maybe<Scalars['String']['output']>;
  networkTimezone?: Maybe<Scalars['String']['output']>;
  parentId?: Maybe<Scalars['Int']['output']>;
  /**
   * Absolute artwork URL. The column holds a bare path for anything indexed
   * before the plugins normalised what they wrote, so it is resolved here
   * rather than in each client.
   */
  posterPath?: Maybe<Scalars['String']['output']>;
  rating?: Maybe<Scalars['Float']['output']>;
  runtime?: Maybe<Scalars['Int']['output']>;
  scrapedAt?: Maybe<Scalars['DateTime']['output']>;
  scrapedTimes: Scalars['Int']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  showStatus?: Maybe<ShowStatus>;
  state: MediaItemState;
  /** Movies only: the earliest Digital/Physical release date TMDB lists. */
  streamingAt?: Maybe<Scalars['NaiveDate']['output']>;
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  updatedAt?: Maybe<Scalars['DateTime']['output']>;
  year?: Maybe<Scalars['Int']['output']>;
};

/** Lightweight season state used for live state subscriptions. */
export type SeasonState = {
  episodes: Array<EpisodeState>;
  expectedFileCount: Scalars['Int']['output'];
  id: Scalars['Int']['output'];
  isRequested: Scalars['Boolean']['output'];
  seasonNumber?: Maybe<Scalars['Int']['output']>;
  state: MediaItemState;
};

export type SeasonSummary = {
  airDate?: Maybe<Scalars['String']['output']>;
  /** Derived from the episode list rather than carried by TVDB. */
  episodeCount: Scalars['Int']['output'];
  id: Scalars['Int']['output'];
  image?: Maybe<Scalars['String']['output']>;
  name?: Maybe<Scalars['String']['output']>;
  number?: Maybe<Scalars['Int']['output']>;
  overview?: Maybe<Scalars['String']['output']>;
};

/**
 * One configurable settings surface — either the instance-wide "general"
 * settings or a single plugin. The frontend renders `schema` + `values`
 * generically; the plugin-only fields are null for the general section.
 */
export type SettingsSection = {
  /** Setup grouping key (plugins only; see `setupGroups`). */
  category?: Maybe<Scalars['String']['output']>;
  configured?: Maybe<Scalars['Boolean']['output']>;
  enabled?: Maybe<Scalars['Boolean']['output']>;
  id: Scalars['String']['output'];
  /** "general" | "plugin". */
  kind: Scalars['String']['output'];
  missingRequiredFields: Array<Scalars['String']['output']>;
  /** JSON array of SettingField descriptors for rendering the form. */
  schema: Scalars['JSON']['output'];
  title: Scalars['String']['output'];
  valid?: Maybe<Scalars['Boolean']['output']>;
  /** Typed values object keyed by field key. */
  values: Scalars['JSON']['output'];
  version?: Maybe<Scalars['String']['output']>;
};

/** An ordered setup section that plugins are grouped under (by `PluginInfo.category`). */
export type SetupGroup = {
  description: Scalars['String']['output'];
  id: Scalars['String']['output'];
  title: Scalars['String']['output'];
};

/** Input for requesting a show (and optionally specific seasons) to be tracked. */
export type ShowRequestInput = {
  /** External request ID for correlation with the originating content service. */
  externalRequestId?: InputMaybe<Scalars['String']['input']>;
  imdbId?: InputMaybe<Scalars['String']['input']>;
  /** Automatically include newly announced seasons with `season_number >= include_future_seasons_from`. */
  includeFutureSeasonsFrom?: InputMaybe<Scalars['Int']['input']>;
  /** Identifier of the external system (e.g. Seerr) that originated this request. */
  requestedBy?: InputMaybe<Scalars['String']['input']>;
  /** Season numbers to request. When omitted all non-special seasons are requested. */
  seasons?: InputMaybe<Array<Scalars['Int']['input']>>;
  /** Title used as a placeholder until indexing fills in the canonical name. */
  title: Scalars['String']['input'];
  tvdbId?: InputMaybe<Scalars['String']['input']>;
};

export type ShowStatus =
  | 'CONTINUING'
  | 'ENDED';

export type SpokenLanguage = {
  englishName?: Maybe<Scalars['String']['output']>;
  iso6391?: Maybe<Scalars['String']['output']>;
  name?: Maybe<Scalars['String']['output']>;
};

export type StorageInsights = {
  biggestTitles: Array<TitleSize>;
  byProfile: Array<LabelTotal>;
  byResolution: Array<LabelTotal>;
  growth: Array<StoragePoint>;
  totalBytes: Scalars['Int']['output'];
  totalFiles: Scalars['Int']['output'];
};

export type StoragePoint = {
  addedBytes: Scalars['Int']['output'];
  /** Library size at the end of that week, from the files' creation dates. */
  cumulativeBytes: Scalars['Int']['output'];
  week: Scalars['NaiveDate']['output'];
};

/** Where a release comes from. */
export type StreamSource =
  | 'TORRENT'
  | 'USENET';

export type StuckItem = {
  /** `S01E02` for an episode. */
  episodeTag?: Maybe<Scalars['String']['output']>;
  itemType: Scalars['String']['output'];
  /** `movie` or `show`, with the ids its page is addressed by. */
  linkType: Scalars['String']['output'];
  mediaItemId: Scalars['Int']['output'];
  /** Why it hasn't downloaded, in one line. */
  reason: Scalars['String']['output'];
  severity: DiagnosisSeverity;
  state: Scalars['String']['output'];
  /** The movie, or the show an episode belongs to. */
  title: Scalars['String']['output'];
  tmdbId?: Maybe<Scalars['String']['output']>;
  tvdbId?: Maybe<Scalars['String']['output']>;
  waitingHours: Scalars['Float']['output'];
};

export type SubscriptionRoot = {
  /** Fires when a media item transitions to the completed state. */
  itemDownloaded: Scalars['Int']['output'];
  /** Fires when a media item transitions to the failed state (scrape or download error). */
  itemFailed: Scalars['Int']['output'];
  /** Fires when a media item transitions to the scraped state. */
  itemScraped: Scalars['Int']['output'];
  /** Fires when one or more media items are deleted. */
  itemsDeleted: Array<Scalars['Int']['output']>;
  /**
   * Stream of live log lines. Replaces the `/logs/stream` SSE endpoint.
   * Each item is a JSON string matching `{ timestamp, level, message, target }`.
   */
  logLines: Scalars['String']['output'];
  mediaItemStateUpdatesByTmdb?: Maybe<MediaItemStateTree>;
  mediaItemStateUpdatesByTvdb?: Maybe<MediaItemStateTree>;
  /** Fires when a new movie item request is created. */
  movieRequested: ItemRequest;
  /** Stream of all UI-notable Riven events. Replaces the `/notifications/stream` SSE endpoint. */
  notifications: RivenNotification;
  /** Fires when a show has been indexed (metadata and episode structure persisted). */
  showIndexed: MediaItem;
  /** Fires when an existing show item request is updated (e.g. new seasons added). */
  showRequestUpdated: ItemRequest;
  /** Fires when a new show item request is created. */
  showRequested: ItemRequest;
};


export type SubscriptionRootMediaItemStateUpdatesByTmdbArgs = {
  tmdbId: Scalars['String']['input'];
};


export type SubscriptionRootMediaItemStateUpdatesByTvdbArgs = {
  tvdbId: Scalars['String']['input'];
};

export type SubtitleTrack = {
  codec?: Maybe<Scalars['String']['output']>;
  language?: Maybe<Scalars['String']['output']>;
};

export type ThroughputPoint = {
  /** Unix seconds the bucket starts. */
  at: Scalars['Int']['output'];
  completed: Scalars['Int']['output'];
  failed: Scalars['Int']['output'];
};

/** How far back a throughput chart looks. */
export type ThroughputWindow =
  | 'DAY'
  | 'FORTNIGHT'
  | 'HOUR'
  | 'MONTH'
  | 'WEEK';

export type TimeToAvailable = {
  /** Items added in the last 30 days that have a file. */
  items: Scalars['Int']['output'];
  medianHours?: Maybe<Scalars['Float']['output']>;
  p90Hours?: Maybe<Scalars['Float']['output']>;
};

export type TitleSize = {
  bytes: Scalars['Int']['output'];
  files: Scalars['Int']['output'];
  itemType: Scalars['String']['output'];
  mediaItemId: Scalars['Int']['output'];
  title: Scalars['String']['output'];
};

export type TmdbCollectionDetails = {
  backdropPath?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  name: Scalars['String']['output'];
  overview?: Maybe<Scalars['String']['output']>;
  parts: Array<TmdbCollectionPart>;
  posterPath?: Maybe<Scalars['String']['output']>;
};

export type TmdbCollectionPart = {
  backdropPath?: Maybe<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  mediaType: Scalars['String']['output'];
  overview?: Maybe<Scalars['String']['output']>;
  posterPath?: Maybe<Scalars['String']['output']>;
  releaseDate?: Maybe<Scalars['String']['output']>;
  title: Scalars['String']['output'];
  year: Scalars['String']['output'];
};

export type TmdbListItem = {
  backdropPath?: Maybe<Scalars['String']['output']>;
  firstAirDate?: Maybe<Scalars['String']['output']>;
  genreIds: Array<Scalars['Int']['output']>;
  /**
   * Names for `genre_ids`, resolved against TMDB's own genre lists. Empty
   * when the lists could not be fetched — the ids are still there.
   */
  genres: Array<Scalars['String']['output']>;
  id: Scalars['Int']['output'];
  indexer: Scalars['String']['output'];
  mediaType: Scalars['String']['output'];
  originalLanguage?: Maybe<Scalars['String']['output']>;
  originalTitle?: Maybe<Scalars['String']['output']>;
  overview?: Maybe<Scalars['String']['output']>;
  popularity?: Maybe<Scalars['Float']['output']>;
  posterPath?: Maybe<Scalars['String']['output']>;
  releaseDate?: Maybe<Scalars['String']['output']>;
  title: Scalars['String']['output'];
  voteAverage?: Maybe<Scalars['Float']['output']>;
  voteCount?: Maybe<Scalars['Int']['output']>;
  year: Scalars['String']['output'];
};

export type TmdbLogoAndCert = {
  certification?: Maybe<Scalars['String']['output']>;
  logo?: Maybe<Scalars['String']['output']>;
};

export type TmdbPage = {
  page: Scalars['Int']['output'];
  results: Array<TmdbListItem>;
  totalPages: Scalars['Int']['output'];
  totalResults: Scalars['Int']['output'];
};

export type Trailer = {
  id?: Maybe<Scalars['String']['output']>;
  key?: Maybe<Scalars['String']['output']>;
  name: Scalars['String']['output'];
  site?: Maybe<Scalars['String']['output']>;
  url?: Maybe<Scalars['String']['output']>;
};

/** A profile's upgrade cutoff. */
export type UpgradeCutoff = {
  /** `720p`, `1080p` or `2160p`. */
  cutoff: Scalars['String']['output'];
  profileName: Scalars['String']['output'];
};

/** One provider's traffic on one day (for the usage-trend chart). */
export type UsenetDailyTraffic = {
  articlesDownloaded: Scalars['Int']['output'];
  bytesDownloaded: Scalars['Int']['output'];
  /** `YYYY-MM-DD`. */
  day: Scalars['String']['output'];
  host: Scalars['String']['output'];
};

/** Lifetime download total for one provider. */
export type UsenetProviderTraffic = {
  articlesDownloaded: Scalars['Int']['output'];
  bytesDownloaded: Scalars['Int']['output'];
  host: Scalars['String']['output'];
};

/** In-process streaming engine health (caches + NNTP fetch counters). */
export type UsenetStreamingHealth = {
  /** Usenet file handles the VFS is currently serving. */
  activeStreams: Scalars['Int']['output'];
  /** Total decoded bytes served from the wire (poll deltas for throughput). */
  bytesDecoded: Scalars['Int']['output'];
  /** Read-ahead hit rate, flattened: the headline figure for a dashboard. */
  cacheHitRate: Scalars['Float']['output'];
  /**
   * Largest budget first, so `read-ahead` — the cache that decides whether a
   * read reaches the network — comes before the ones behind it.
   */
  caches: Array<CacheHealth>;
  /** Segments known permanently missing on every provider. */
  deadSegments: Scalars['Int']['output'];
  /** Fetch success rate over all wire fetches, 0.0–1.0. */
  fetchSuccessRate: Scalars['Float']['output'];
  /** Fetches that exhausted retries or hit a missing article. */
  fetchesFailed: Scalars['Int']['output'];
  /** Successful wire fetches (cache misses that decoded cleanly). */
  fetchesOk: Scalars['Int']['output'];
  /** Segments being fetched + decoded right now. */
  inFlight: Scalars['Int']['output'];
};

/** Health of one usenet-backed title, enriched for display. */
export type UsenetTitleHealth = {
  /** Unix seconds of the last check (null if never checked). */
  checkedAt?: Maybe<Scalars['Int']['output']>;
  errorSegments: Scalars['Int']['output'];
  fileIndex: Scalars['Int']['output'];
  infoHash: Scalars['String']['output'];
  mediaItemId?: Maybe<Scalars['Int']['output']>;
  mediaType?: Maybe<Scalars['String']['output']>;
  /** Missing segments as a percentage of those sampled. */
  missingPct: Scalars['Float']['output'];
  missingSegments: Scalars['Int']['output'];
  /** Unix seconds of the next scheduled auto-repair (null if none pending). */
  nextRepairAt?: Maybe<Scalars['Int']['output']>;
  posterPath?: Maybe<Scalars['String']['output']>;
  /** Auto-repair attempts made so far (0 if none / not applicable). */
  repairAttempts: Scalars['Int']['output'];
  sampledSegments: Scalars['Int']['output'];
  /** `healthy` | `unhealthy` | `not_media` | `not_ingested` | `unknown` | `checking`. */
  status: Scalars['String']['output'];
  /** `S05E03 · Sand Job` for episodes, year for movies. */
  subtitle?: Maybe<Scalars['String']['output']>;
  /** Show/movie title for display. */
  title?: Maybe<Scalars['String']['output']>;
  totalSegments: Scalars['Int']['output'];
};

/** Title-health counts grouped by status, for the dashboard summary line. */
export type UsenetTitleHealthSummary = {
  healthy: Scalars['Int']['output'];
  notIngested: Scalars['Int']['output'];
  /** Every article present, but the bytes are not a video container. */
  notMedia: Scalars['Int']['output'];
  total: Scalars['Int']['output'];
  unhealthy: Scalars['Int']['output'];
  /** Catch-all for any other status (e.g. `checking`/`unknown`). */
  unknown: Scalars['Int']['output'];
};

/** Download-traffic accounting across all usenet providers. */
export type UsenetTraffic = {
  /** Per-provider per-day series over the last two weeks (oldest first). */
  daily: Array<UsenetDailyTraffic>;
  /** Lifetime totals per provider, busiest first. */
  providers: Array<UsenetProviderTraffic>;
  totalArticlesDownloaded: Scalars['Int']['output'];
  totalBytesDownloaded: Scalars['Int']['output'];
};

/**
 * Riven's privilege ladder. Ordered: every check is `role >= minimum`.
 *
 * Exposed to GraphQL as an enum rather than a string so the set of roles is
 * part of the schema — a client cannot invent a fourth one, and adding one here
 * is a visible schema change rather than a new magic string.
 */
export type UserRole =
  | 'ADMIN'
  | 'MANAGER'
  | 'USER';

export type VideoMetadata = {
  bitDepth?: Maybe<Scalars['Int']['output']>;
  codec?: Maybe<Scalars['String']['output']>;
  frameRate?: Maybe<Scalars['Float']['output']>;
  hdrType?: Maybe<Scalars['String']['output']>;
  resolutionHeight?: Maybe<Scalars['Int']['output']>;
  resolutionWidth?: Maybe<Scalars['Int']['output']>;
};

/**
 * What the caller may do, as the backend understands it.
 *
 * A list rather than a field per capability: adding one becomes a single edit
 * here, and clients receive it without a change on their side. The frontend
 * tests membership; it never derives anything from `role`.
 */
export type Viewer = {
  capabilities: Array<Capability>;
  role: UserRole;
};

export type YearRelease = {
  count: Scalars['Int']['output'];
  year: Scalars['Int']['output'];
};
