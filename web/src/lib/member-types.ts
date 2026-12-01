// Shapes returned by GET /api/member/* (port of src/lib/member-data.ts).
export type { MemberEbook } from "@/lib/ebooks";

export interface MemberOrder {
  id: string;
  order_number: string;
  total_amount: number;
  payment_status: string;
  shipping_status: string;
  shipping_courier: string | null;
  shipping_tracking_number: string | null;
  created_at: string;
  items: string[];
}

export interface MemberCourse {
  product_id: string;
  slug: string;
  title: string;
  thumbnail_url: string | null;
  total_lessons: number;
  completed_lessons: number;
}

export interface MemberBooking {
  id: string;
  product_title: string;
  booking_date: string;
  start_time: string;
  end_time: string;
  meeting_link: string | null;
  status: string;
}

export interface MemberTicket {
  id: string;
  product_title: string;
  ticket_code: string;
  event_date: string | null;
  event_location: string | null;
  event_meeting_url: string | null;
  status: string;
}

export interface MemberMembership {
  id: string;
  product_title: string;
  status: string;
  expires_at: string;
  community_link: string | null;
}
