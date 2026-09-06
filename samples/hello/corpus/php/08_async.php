<?php
// Fetch helper.
function fetch_json(string $url): array
{
    $raw = file_get_contents($url);
    return json_decode($raw, true) ?? [];
}
