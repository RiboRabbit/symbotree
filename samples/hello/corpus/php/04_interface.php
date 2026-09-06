<?php
// Renderer contract.
interface Renderer
{
    public function render(string $view, array $data = []): string;
}
