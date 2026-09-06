<?php
// Greeting helper.
function greet(string $name): string
{
    return "hello, {$name}";
}

echo greet("symbotree");
