<p align="center">
  <img src="harbour-georeminder/icons/172x172/harbour-georeminder.png" width="128" alt="GeoRemind icon">
</p>

<h1 align="center">GeoRemind</h1>

<p align="center"><strong>Reminders that know where you are.</strong></p>

GeoRemind is a small offline geo-reminder app for Sailfish OS. It reminds you about things when you reach — or leave — a place.

The application sources are in [`harbour-georeminder/`](harbour-georeminder/).

## What it is for

Save a location (your home, a shop, a gas station), attach a reminder with a radius, and choose when it should fire: on arrival, on departure, or both. GeoRemind watches your location in the background and notifies you at the right moment, with a choice of sounds. It works without a network connection and has no built-in map.

## Easy to use

- Add a location from GPS, from a copied `geo:` link, or by pasting coordinates — one line is enough.
- Create a reminder in a couple of taps: pick a location, set the radius and the trigger.
- Choose one of six alert sounds, including louder and more insistent options.
- Let the alert play once, or repeat every 3 seconds until you dismiss the card.
- Turn on vibration so a reminder in your pocket is easier to notice.
- When it fires, mark it done or snooze it for 1, 5, 10 or 15 minutes.
- Manage everything with simple swipes and dropdowns, designed for one-handed use.
- Open **About** from the pull-down menu for a short guide and the current version.

Coordinates can be entered as `lat, lon`, `geo:` links, Google Maps / OSM links, DMS, geohash, UTM or MGRS.

## Languages

The interface follows the device locale. English is the source and fallback language, so any string without a translation is shown in English. Ready-made catalogs are included for Russian, French, German and Finnish.

## Install

```sh
devel-su rpm -Uvh harbour-georeminder-1.3.0-1.aarch64.rpm
```

The ready-made RPM for Sailfish OS 5.1 (aarch64) is attached to the
[latest release](https://github.com/boshtannik/harbour-georeminder/releases/latest).

## Build

```sh
cd harbour-georeminder
sg docker -c './mbuild.sh --release'
```

The core is written in Rust; the interface uses QML/Silica.
