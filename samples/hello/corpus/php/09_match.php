<?php
// Status mapping.
function label_for(int $status): string
{
    return match ($status) {
        200 => "ok",
        404 => "missing",
        default => "error",
    };
}
