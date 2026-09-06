<?php
// Route table.
function routes(): array
{
    return [
        "GET /" => "home",
        "GET /health" => "healthz",
    ];
}
