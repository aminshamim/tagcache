import { EventsFeed } from '../components/EventsFeed';

export default function EventsPage() {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-3xl font-bold text-ink">Activity</h1>
        <p className="text-sm text-gray-500 mt-1">Changes made from this browser tab since you opened it. Changes made by your applications are not listed.</p>
      </div>
      <EventsFeed />
    </div>
  );
}
