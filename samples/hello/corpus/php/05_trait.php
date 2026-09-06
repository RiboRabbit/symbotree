<?php
// Timestamp helpers.
trait HasTimestamps
{
    public function touch(): void
    {
        $this->updatedAt = time();
    }
}
