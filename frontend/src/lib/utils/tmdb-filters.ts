/**
 * Pure TMDB genre, rating, language, and sort definitions shared across
 * Discover filters (`FilterStore` and Explore Discover helpers).
 */

export const MOVIE_GENRES = [
	{ id: 28, name: "Action" },
	{ id: 12, name: "Adventure" },
	{ id: 16, name: "Animation" },
	{ id: 35, name: "Comedy" },
	{ id: 80, name: "Crime" },
	{ id: 99, name: "Documentary" },
	{ id: 18, name: "Drama" },
	{ id: 10751, name: "Family" },
	{ id: 14, name: "Fantasy" },
	{ id: 36, name: "History" },
	{ id: 27, name: "Horror" },
	{ id: 10402, name: "Music" },
	{ id: 9648, name: "Mystery" },
	{ id: 10749, name: "Romance" },
	{ id: 878, name: "Science Fiction" },
	{ id: 10770, name: "TV Movie" },
	{ id: 53, name: "Thriller" },
	{ id: 10752, name: "War" },
	{ id: 37, name: "Western" },
] as const;

export const TV_GENRES = [
	{ id: 10759, name: "Action & Adventure" },
	{ id: 16, name: "Animation" },
	{ id: 35, name: "Comedy" },
	{ id: 80, name: "Crime" },
	{ id: 99, name: "Documentary" },
	{ id: 18, name: "Drama" },
	{ id: 10751, name: "Family" },
	{ id: 10762, name: "Kids" },
	{ id: 9648, name: "Mystery" },
	{ id: 10763, name: "News" },
	{ id: 10764, name: "Reality" },
	{ id: 10765, name: "Sci-Fi & Fantasy" },
	{ id: 10766, name: "Soap" },
	{ id: 10767, name: "Talk" },
	{ id: 10768, name: "War & Politics" },
	{ id: 37, name: "Western" },
] as const;

export const CONTENT_RATINGS = [
	"NR",
	"G",
	"PG",
	"PG-13",
	"R",
	"NC-17",
] as const;
export type ContentRating = (typeof CONTENT_RATINGS)[number];

export const LANGUAGE_OPTIONS = [
	{ value: "", label: "All Languages" },
	{ value: "en", label: "English" },
	{ value: "es", label: "Spanish" },
	{ value: "fr", label: "French" },
	{ value: "de", label: "German" },
	{ value: "it", label: "Italian" },
	{ value: "pt", label: "Portuguese" },
	{ value: "ja", label: "Japanese" },
	{ value: "ko", label: "Korean" },
	{ value: "zh", label: "Chinese" },
	{ value: "hi", label: "Hindi" },
	{ value: "ru", label: "Russian" },
] as const;

export const SORT_OPTIONS = [
	{
		value: "popularity.desc",
		label: "Most Popular",
		allowedFor: ["movie", "tv"],
	},
	{
		value: "popularity.asc",
		label: "Least Popular",
		allowedFor: ["movie", "tv"],
	},
	{
		value: "vote_average.desc",
		label: "Highest Rated",
		allowedFor: ["movie", "tv"],
	},
	{
		value: "vote_average.asc",
		label: "Lowest Rated",
		allowedFor: ["movie", "tv"],
	},
	{
		value: "primary_release_date.desc",
		label: "Newest",
		allowedFor: ["movie", "tv"],
	},
	{
		value: "primary_release_date.asc",
		label: "Oldest",
		allowedFor: ["movie", "tv"],
	},
	{ value: "revenue.desc", label: "Highest Revenue", allowedFor: ["movie"] },
] as const;
